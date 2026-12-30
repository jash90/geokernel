// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentNumber.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoIntervalUtil.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/AlgebraProcessor.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdIf.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentListExpression.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoListMinMax.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoReverse.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoFirst.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLast.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSort.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoAppend.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoJoin.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Arithmetic expressions: `c = a + 2*b`, `M = (A + B) / 2`.
//!
//! An expression is parsed once into a tree of [`Node`]s, kept in a side
//! table owned by the [`Construction`]; the object itself holds only a small
//! [`ExprDef`] handle. The tree is evaluated as GeoGebra's
//! `ExpressionNode.evaluate` does (see [`eval`]), and the objects it reads
//! are its parents in the dependency graph.
//!
//! An expression that reads no object is evaluated once and becomes a free
//! number, point or vector, as in GeoGebra.
//!
//! Comparisons and logical operators make boolean objects (`b = a < 3`,
//! `AlgoDependentBoolean`): compared as doubles within 1e-8, never
//! undefined (a comparison of an undefined number is false). A boolean is
//! also the number 1 or 0. A constant boolean (`b = 1 < 2`) stays an
//! expression object: the kernel has no free boolean.
//!
//! Lists (`{1, 2, 3}`, `{A, B}`, `Sequence(k^2, k, 1, n)`) are list
//! objects whose elements are kept, flattened, in their entry (see
//! [`list`]); `l(n)`, `Element`, `Length` and `Sum` read them, and
//! arithmetic combines them element by element. Every list is an expression
//! object, also a constant one: the kernel has no free list. A list is not
//! allowed in a function of `x`.
//!
//! A function `f(x) = ...` keeps its tree and is evaluated wherever it is
//! used: sampled through [`function_value`], expanded inside other
//! functions (`g(x) = f(x) + 1`), or applied to a number (`v = f(2)`).
//!
//! An [`ExprDef`] is valid only in the construction that made it: adding it
//! anywhere else, or adding it a second time, is
//! [`Error::UnknownObject`](crate::Error::UnknownObject). To rebuild an
//! expression object elsewhere, take its tree with
//! [`Construction::expression`] and add it with
//! [`Construction::add_expression`]; the tree is checked again there.
//!
//! # Where a new command goes
//!
//! A command that expressions compute themselves (`If`, `Sequence`, `Sum`,
//! `Mod`, ...) lives in `commands/<group>.rs`, where `<group>` is its
//! `group` column in `docs/command-matrix.csv`, and its tests in
//! `commands/<group>/tests.rs`. The group file holds its name, how it is
//! parsed, its type and its evaluation; `parse`, `types` and `eval` only
//! ask the groups in turn (see `commands/mod.rs`). Its node is a variant of
//! [`ListOp`] (a command of a list) or [`Bin`] (a command of two numbers),
//! added in the enum's block of its group; a command of another shape needs
//! a new [`Node`] first. A group without a file yet adds one and registers
//! it in `commands/mod.rs`.

mod cas;
pub(crate) mod parametric;
pub(crate) mod parametric_conic;
#[cfg(feature = "giac")]
pub(crate) use cas::calculus as giac_calculus;
#[cfg(feature = "giac")]
pub(crate) use cas::rewrite_geometry;
#[cfg(feature = "giac")]
pub(crate) use cas::{ode_constant_start, solve_ode};
#[cfg(feature = "giac")]
pub(crate) use cas::{solve_curve_pair, CurveCoordinates};

thread_local! {
    static CAS_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` as the reference runs with its CAS switched off
/// (`App.enableCAS(false)`, how the `nocas` topics of the golden data are
/// recorded): the commands that ask the CAS behave as in a build without
/// one.
pub fn without_cas<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            CAS_OFF.with(|off| off.set(self.0));
        }
    }
    let _restore = Restore(CAS_OFF.with(|off| off.replace(true)));
    f()
}

/// Whether the reference's CAS answers in this process: the Giac backend,
/// also when its library fails. Without it the commands that use the CAS
/// behave as in the reference without one.
pub(crate) fn has_cas() -> bool {
    if CAS_OFF.with(std::cell::Cell::get) {
        return false;
    }
    #[cfg(feature = "giac")]
    {
        geo_giac::backend() != geo_giac::Backend::KernelOnly
    }
    #[cfg(not(feature = "giac"))]
    {
        false
    }
}
pub use cas::CasRow;
mod commands;

/// The order of `GeoText.getComparator`: texts compared without accents,
/// then as they are, both by UTF-16 units (as `Sort` of texts orders them).
pub(crate) fn text_order(a: &str, b: &str) -> std::cmp::Ordering {
    use commands::text::strings::{java_cmp, remove_accents};
    java_cmp(&remove_accents(a), &remove_accents(b)).then_with(|| java_cmp(a, b))
}
/// The thin singular value decomposition of the `SVD` command (`U`, the
/// singular values in descending order, `V`), for a matrix with at least
/// as many rows as columns.
pub use commands::function_analysis::singular_value_decomposition;
pub(crate) use commands::probability::erf_inv;
pub(crate) use commands::random::integer_between;
/// The complex arithmetic of GeoGebra's expressions (commons-math `Complex`).
pub(crate) mod complex;
mod decimal;
pub(crate) mod derivative;
mod distributions;
mod draws;
mod element_of;
/// Equations in `x` and `y` as lines and conics (see the module docs).
pub(crate) mod equation;
mod eval;
pub(crate) mod evaluatable;
mod exact_count;
pub(crate) mod fraction;
mod graph_samples;
pub(crate) mod inequality;
pub(crate) mod inline;
mod inverse;
pub(crate) mod range_functions;
pub(crate) mod scalar_copy;
mod sequence_product;
#[cfg(test)]
pub(crate) use eval::with_work_limit;
pub(crate) use eval::{carrier_deadline, charge_carrier, charge_carrier_units, deadline_from};
pub(crate) use eval::{reserve_work, shared_work_refusals, with_work_deadline, work_deadline};
#[doc(hidden)]
pub use eval::{work_done, MAX_ELEMENTS, MAX_EVALUATION_WORK, MAX_OVERRUN, SAMPLE_CALL_WORK};

/// Shared expression-work allowance for one intersection solve.
pub(crate) struct IntersectionWork(eval::Lists);

impl IntersectionWork {
    pub(crate) fn new() -> Self {
        Self(eval::Lists::new(Vec::new()))
    }

    pub(crate) fn charge(&self, units: u64) -> bool {
        self.0.charge(units)
    }

    pub(crate) fn sample_system(&self, c: &Construction, id: Id, t: f64, state: &[f64]) -> f64 {
        if !self.charge(1) {
            return f64::NAN;
        }
        system_value(c, id, t, state, &self.0).num()
    }

    pub(crate) fn exhausted(&self) -> bool {
        self.0.over()
    }

    /// The subtree `i` of the two-variable function `e` at `(x, y)`, with
    /// the function's first two locals bound to the coordinates.
    pub(crate) fn sample_plane(&self, c: &Construction, e: &Entry, i: u32, x: f64, y: f64) -> f64 {
        if !self.charge(1) {
            return f64::NAN;
        }
        let env = eval::Env::Pair(x, y);
        let ctx = eval::Ctx::<true> {
            meter: Some(&self.0),
            ..eval::Ctx::new(c, e, &env)
        };
        let first = eval::Local {
            depth: 0,
            value: eval::Val::N(x),
            run: None,
            vector: false,
            text: None,
            object: None,
            up: None,
            position: 0,
        };
        let second = eval::Local {
            depth: 1,
            value: eval::Val::N(y),
            run: None,
            vector: false,
            text: None,
            object: None,
            up: Some(&first),
            position: 0,
        };
        eval::Ctx {
            locals: Some(&second),
            ..ctx
        }
        .fast(i)
    }
}

fn system_value(c: &Construction, id: Id, t: f64, state: &[f64], meter: &eval::Lists) -> eval::Val {
    use eval::Val::N;
    // a copy of a list element evaluates the function it copies
    let id = copied_object(c, id).unwrap_or(id);
    // an expression, or the tree a command keeps (`ParseToFunction`)
    let Some(function) = function_object_entry(c, id) else {
        return N(f64::NAN);
    };
    let env = eval::Env::Pair(t, state.first().copied().unwrap_or(0.0));
    let ctx = eval::Ctx::<true> {
        meter: Some(meter),
        ..eval::Ctx::new(c, function, &env)
    };
    match (c.value(id), ctx.node(function.root)) {
        (Value::FunctionNVar, Node::SystemFunction(arity, f)) => {
            let mut args = [0.0; 16];
            let n = usize::from(arity.saturating_sub(1));
            if n == 0 || n > args.len() {
                return N(f64::NAN);
            }
            let supplied = state.len().min(n);
            args[..supplied].copy_from_slice(&state[..supplied]);
            let time = eval::Local {
                depth: 0,
                value: N(t),
                run: None,
                vector: false,
                text: None,
                object: None,
                up: None,
                position: 0,
            };
            eval::system_locals(
                &eval::Ctx {
                    locals: Some(&time),
                    ..ctx
                },
                f,
                1,
                &args[..n],
            )
        }
        (Value::Function, _) => {
            if function.function_of_y {
                let env = eval::Env::Value(state.first().copied().unwrap_or(f64::NAN));
                N(eval::Ctx { env: &env, ..ctx }.fast(function.root))
            } else {
                N(ctx.fast(function.root))
            }
        }
        (Value::FunctionNVar, Node::Cas(..)) => N(ctx.fast(function.root)),
        (Value::FunctionNVar, _) => {
            N(
                equation::sample_side(c, id, t, state.first().copied().unwrap_or(0.0), meter)
                    .unwrap_or(f64::NAN),
            )
        }
        _ => N(f64::NAN),
    }
}

pub(crate) mod lex;
pub use lex::plain_number;
pub(crate) use lex::{is_name_char, number_end};
pub(crate) mod list;
pub(in crate::expr) use commands::text::TextOp;
pub(crate) use list::{same_slots, Slot, TextItem};
pub use list::{
    CanvasMember, Element, List, MAX_CANVAS_LIST_ITEMS, MAX_FRAME_CANVAS_LIST_ITEMS,
    MAX_PASS_CANVAS_LIST_ITEMS,
};
pub(crate) mod math;
pub(crate) mod names;
mod parameters;
pub(crate) mod parse;
use parameters::function_with_variable;
pub(crate) use parameters::{rebinds_on_read, reset_command_variable, saved_command_function};
pub use parameters::{saved_function_expression, saved_function_replay};
pub(crate) use parse::compound::splits_call;
pub(crate) mod special;
pub(crate) mod symbolic;
mod zeta;
pub(crate) use parse::{Parsed, MAX_DEPTH};
mod types;
mod wide;
pub(crate) mod wrap;

use crate::algo::intersect::Hint;
use crate::algo::vector::VectorDef;
use crate::kernel::angle::AngleStyle;
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
pub(crate) use decimal::Dec;

/// Handle of an expression object's tree, valid only in the construction
/// that made it; see the module documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExprDef {
    kind: Kind,
    pub(crate) angle_style: AngleStyle,
    allows_infinite_point: bool,
    index: u32,
}

impl ExprDef {
    pub fn kind(&self) -> Kind {
        self.kind
    }
}

/// One node of an expression tree. Children are indices into the same
/// arena and always smaller than the index of their parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Node {
    /// A constant (`MyDouble`): a literal, `π`, `e`, `∞` or `?`.
    Num(f64),
    /// The factor GeoGebra puts in front of a negated term.
    MinusOne,
    /// The degree sign, `π/180` with one angle dimension.
    Degree,
    /// A signed DMS literal or an angle unit, in radians.
    AngleLiteral(f64),
    /// The imaginary unit `ί` or `i` (`Kernel.getImaginaryUnit`): the
    /// complex number (0, 1).
    Imaginary,
    Obj(Id),
    /// The variable `x` of a function, and of an equation in `x` and `y`
    /// (see [`equation`]).
    Var,
    /// The variable `y` of an equation in `x` and `y`; GeoGebra's
    /// `FunctionVariable` "y", which the parser of an equation reads
    /// (`Equation.initEquation`). Never in the tree of a function or a
    /// plain expression: only [`equation`] makes this node, and it leaves
    /// no `y` in the coefficient trees it builds.
    VarY,
    /// A command computed inside the expression, with the intersection
    /// hint it got when the expression was parsed.
    Cmd(Def, Hint),
    /// `(x, y)`.
    Tuple(u32, u32),
    /// `(r; φ)`.
    Polar(u32, u32),
    /// Inline vector command with a coordinate expression.
    Vector(u32),
    Un(Un, u32),
    Bin(Bin, u32, u32),
    /// `beta(a, b, x)`, the incomplete beta function, which is the
    /// regularized one times `beta(a, b)`; or the regularized incomplete
    /// beta function (`betaRegularized`, `ibeta`) itself.
    BetaIncomplete {
        regularized: bool,
        a: u32,
        b: u32,
        x: u32,
    },
    Algebra(AlgebraOp, u32, u32),
    Cas(cas::Op, u32, u32),
    CasVariable(u8),
    Text,
    TextCmd(TextOp, u32, u32),
    /// A financial command (`Rate`, `Periods`, ...) of three to six
    /// numbers; the argument roots fill the array from the front, the rest
    /// stays [`NONE`].
    Financial(Finance, [u32; 6]),
    Probability(commands::probability::Probability, [u32; 4]),
    /// A random number (`random()`, `RandomBetween`, `RandomUniform`) and
    /// its bounds ([`NONE`] when absent).
    Random(commands::random::RandomOp, [u32; 2]),
    /// A list of `n` random numbers (`RandomBetween(a, b, n)`,
    /// `RandomUniform(a, b, n)`): the bounds and `n`.
    RandomList(commands::random::RandomOp, [u32; 3]),
    Relation {
        objects: [Id; 4],
        count: u8,
        list: Option<Id>,
    },
    Base {
        to: bool,
        value: u32,
        radix: u32,
    },
    /// A numerical extremum on a bounded interval. The function's x is local.
    Extremum(bool, u32, u32, u32),
    RootList(u32),
    InequalityVertices(u32),
    FunctionAsymptotes(u32),
    VertexForm(u32),
    Iteration {
        mode: IterationMode,
        collect: bool,
        formula: u32,
        initial: u32,
        count: u32,
        kind: Option<Kind>,
    },
    /// Quotient or remainder of two polynomial functions of the same x.
    PolynomialPart(bool, u32, u32),
    /// Reference to a function as a list element.
    FunctionObject(Id),
    SystemFunction(u8, u32),
    /// A function object applied to an argument.
    Apply(Id, u32),
    Apply2(Id, u32, u32),
    /// A named function with three or more arguments. As with Call,
    /// its argument roots are a contiguous run of Item nodes.
    ApplyN(Id, u32, u32),
    Side(Id, bool),
    /// The symbolic inverse of a function expression in `x`.
    Inverse(u32),
    /// Dilation of a function or list by a factor about an optional point.
    Dilate(u32, u32, u32),
    /// A transformation of a list: `Translate(src, vector)`,
    /// `Rotate(src, angle[, centre])`, `Mirror(src, mirror)`,
    /// `Shear(src, axis, ratio)` and `Stretch(src, axis, ratio)` or
    /// `Stretch(src, vector)`. The source, the object of the
    /// transformation and its third argument ([`NONE`] when absent).
    Transform(TransformOp, u32, u32, u32),
    /// A one-argument function name without brackets, waiting for its
    /// argument (`sin a`). Never left in a finished tree.
    FnName(Un),
    /// `true` or `false` (`MyBoolean`).
    Bool(bool),
    /// `If(condition, then, rest)`: `rest` is the else branch, the next
    /// condition of a longer `If` (another `If` node of the same mode), or
    /// [`NONE`].
    If(IfMode, u32, u32, u32),
    /// `{a, b, ...}`: the elements are the [`Node::Item`]s from the first
    /// index on, as many as the second says, one after the other.
    List(u32, u32),
    /// The cell slots in a rectangular range in column-major order.
    CellRange(u32, u32, Elem),
    CellItem(Id),
    CellWatch(Id),
    CellLookup(u32, u32, Kind),
    /// One element of a list literal.
    Item(u32),
    /// A named geometric object in a list literal.
    ItemObject(Id),
    /// A command on a list and an optional number ([`NONE`] when absent).
    ListOp(ListOp, u32, u32),
    /// `Sequence(n)`, `Sequence(a, b)` and `Sequence(a, b, step)`
    /// (`AlgoSequenceRange`): from ([`NONE`] for `Sequence(n)`), to, step
    /// ([`NONE`] when absent).
    Range(u32, u32, u32),
    /// `Sequence(expression, k, from, to, step)` (`AlgoSequence`): the
    /// expression, from, to, step ([`NONE`] when absent), and the depth of
    /// its variable `k`, a [`Node::Local`].
    Seq(u32, u32, u32, u32, u32),
    /// A list command of more arguments than [`Node::ListOp`] holds: its
    /// `len` arguments are the nodes from `first` on (`Take`, `Zip`, ...).
    Call(CallOp, u32, u32),
    /// The variable of the enclosing `Sequence` of this depth (0 for the
    /// outermost).
    Local(u32, Elem),
    Filter {
        keep: bool,
        list: u32,
        condition: u32,
        local: u32,
        elem: Elem,
        explicit: bool,
    },
    Defined(u32, bool),
    ObjectDefined(Id),
    /// `Min(interval)` (true) or `Max(interval)` of a named interval.
    IntervalBound(bool, Id),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum IterationMode {
    Unary,
    Indexed,
    Local { first: u32, count: u32 },
}

/// The transformation a [`Node::Transform`] applies to a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TransformOp {
    Translate,
    /// `Rotate(list, angle)` and `Rotate(list, angle, point)`.
    Rotate,
    /// `Mirror` and `Reflect`, in a point, a line or a circle.
    Mirror,
    Shear,
    /// `Stretch(list, line, ratio)` and `Stretch(list, vector)`.
    Stretch,
}

/// Numeric commands with a scalar or list result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlgebraOp {
    Division,
    PrimeFactors,
    Divisors,
    DivisorsList,
    DivisorsSum,
    IsPrime,
    IsInteger,
}

impl AlgebraOp {
    fn makes_list(self) -> bool {
        matches!(
            self,
            Self::Division | Self::PrimeFactors | Self::DivisorsList
        )
    }
}

/// The commands behind a [`Node::Call`] (see there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CallOp {
    /// `Take(list, from[, to])` (`AlgoTake`).
    Take,
    /// `IndexOf(object, list[, start])` (`AlgoIndexOf`).
    IndexOf,
    /// `Insert(object, list, position)` (`AlgoInsert`).
    Insert,
    /// `Classes(list, number of classes | start, width)` (`AlgoClasses`).
    Classes,
    /// `Frequency(...)` (`AlgoFrequency`).
    Frequency,
    /// `Percentile(data, [frequencies,] probability)` (`AlgoPercentile`).
    Percentile,
    /// `Zip(expression, variable, list, ...)` (`AlgoZip`): the expression,
    /// then a [`Node::Local`] and its list per variable.
    Zip,
    /// `Zip(Object(k), k, {"a", ...})`: the template kind and one
    /// resolved object or undefined placeholder per literal name.
    ZipObjects(Kind),
    /// `Product(expression, variable, from, to)` (`AlgoFoldExpression`).
    Fold,
    /// `Sum(expression, variable, from, to)` (`AlgoFoldExpression` with
    /// `PLUS`, `CmdSum.processSymb`): the same shape, added up.
    SumFold,
    /// `l(i, x[, y])`: the list, the index and the arguments of the
    /// function at the index (see [`element_of`]).
    ElementOf,
    /// A function of `x` written as an item of a `Zip` list: the expression,
    /// wrapped in an [`Node::Item`]. The `Zip` variable bound to it is a
    /// function, applied by [`CallOp::LocalApply`].
    Lambda,
    /// `f(a, b, ...)` where `f` is the variable of a `Zip`: the variable,
    /// then every argument, each wrapped in an [`Node::Item`]. Applies the
    /// function the variable holds, or multiplies by the arguments when it
    /// holds a number (`MULTIPLY_OR_FUNCTION`).
    LocalApply,
    /// Arithmetic involving a function object in a point step. The two
    /// operands suffice for Length and IsDefined. A function result is
    /// never a number and cannot itself supply a step.
    FunctionShape,
    /// An application of a primed function in a saved vertical
    /// increment. The first item names its original function. A
    /// second item applies that derivative to a number or a list.
    StepDerivative(u32),
    /// A prime with a free variable as its argument, bound by an
    /// enclosing command. Unlike a numeric call it checks the function.
    StepFormalDerivative(u32),
    /// Sample a function operand of an integrand at its variable.
    StepFunctionValue,
    /// Integral and derivative commands inside a saved point step.
    /// Their functions have no object id in the document.
    StepIntegral {
        numeric: bool,
    },
    StepDifferentiate {
        numeric: bool,
    },
}

/// The commands that read a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListOp {
    // the list group (`commands/list.rs`)
    /// `l(n)`: rounded, from 1; a negative index counts from the end
    /// (`ExpressionNodeEvaluator.handleElementOf`).
    Index,
    /// `Element(l, n)`: rounded, from 1 (`AlgoListElement`).
    Element(Option<Kind>),
    /// `l(n)` of a list of objects: a copy of the element as
    /// `Element(l, n)` makes it, with the index of `l(n)`: a negative one
    /// counts from the end (`handleElementOf`).
    ObjectIndex(Option<Kind>),
    /// An intermediate index of `Element(list, row, ..., column)`.
    ElementRow,
    /// The active selection of a list displayed as a drop-down.
    SelectedIndex,
    SelectedElement(Kind),
    /// `Product(list)` and `Product(list, n)` (`AlgoStats1D`).
    Product,
    /// `Reverse(list)` (`AlgoReverse`).
    Reverse,
    /// `First(list)`, `First(list, n)` and `Last` (`AlgoFirst`, `AlgoLast`).
    First,
    Last,
    /// `First(Function(list), n)`: the points of the freehand function of
    /// the list written inline (`AlgoFirstLocus`).
    FirstFreehand,
    /// `Sort(list)` of numbers or points (`AlgoSort`).
    Sort,
    /// `Append(list, object)` and `Append(object, list)`: the second
    /// operand is the object (`AlgoAppend`).
    Append,
    Prepend,
    /// `Join(list of lists)`; `Join(l1, l2, ...)` joins the list of its
    /// arguments (`AlgoJoin`).
    Join,
    /// `Take` is a [`Node::Call`]; `RemoveUndefined(list)`
    /// (`AlgoRemoveUndefined`).
    RemoveUndefined,
    /// `Unique(list)` (`AlgoUnique`).
    Unique,
    /// `Flatten(list)` (`AlgoFlatten`).
    Flatten,
    /// `PointList(list)` (`AlgoPointList`).
    PointList,
    /// `OrdinalRank(list)` (`AlgoOrdinalRank`).
    OrdinalRank,
    /// `TiedRank(list)` (`AlgoTiedRank`).
    TiedRank,
    /// `Union(l1, l2)` (`AlgoUnion`); `Intersection(l1, l2)`
    /// (`AlgoIntersection`); `Remove(l1, l2)` (`AlgoRemove`). Two polygons
    /// in `Union` make the clip of `algo::polygon_clip` instead.
    Union,
    Intersect,
    Remove,

    // statistics (`commands/statistics.rs`)
    /// `Sum(list)` and `Sum(list, n)` of numbers (`AlgoStats1D`).
    Sum,
    /// Descriptive statistics of raw or weighted data.
    Mean,
    Variance,
    Sd,
    SampleVariance,
    SampleSd,
    Mad,
    Median,
    Q1,
    Q3,
    Mode,
    GeometricMean,
    HarmonicMean,
    RootMeanSquare,
    Covariance,
    Pmcc,
    Sxy,
    SigmaXy,
    Spearman,
    MeanX,
    MeanY,
    SdX,
    SdY,
    SampleSdX,
    SampleSdY,
    Syy,
    SigmaYy,
    /// `points` and `angle` tell the dispatch on the first element as the
    /// command was made; `late` that the list was of local variables, so
    /// each evaluation reads its first element instead.
    Sxx {
        points: bool,
        angle: bool,
        late: bool,
    },
    SigmaXX {
        points: bool,
        angle: bool,
        late: bool,
    },
    /// The output of an `AlgoStats1D` command whose list started with an
    /// angle when it was made: the command at the first operand, as an
    /// unbounded angle.
    AngleStat,

    // algebra (`commands/algebra.rs`)
    /// `Min(list)` and `Max(list)` (`AlgoListMinMax`).
    Min,
    Max,
    Gcd,
    Lcm,

    // geometry (`commands/geometry.rs`)
    /// `Length(list)`.
    Length,
    /// `Dot(list, list)` and `Cross(list, list)`.
    Dot,
    Cross,
    /// `Determinant(matrix)` and `MatrixRank(matrix)` inside expressions.
    Determinant,
    Normalize,
    Svd,
    MatrixRank,
    Transpose,
    Rref,
    Invert,
    Dimension,
    MatrixDimension,
    Identity,
    ApplyMatrix,
    ApplyMatrixCoordinates {
        vector: bool,
    },
}

impl ListOp {
    /// Whether the result is a list.
    pub(crate) fn makes_list(self) -> bool {
        commands::makes_list(self)
    }
}

/// No node: the missing else branch of an `If`.
pub(crate) const NONE: u32 = u32::MAX;

/// How an `If` decides (`CmdIf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IfMode {
    /// `AlgoIf`, the command of an expression that is not a function of
    /// `x` in its conditions: the first true condition picks its branch;
    /// an undefined condition is false; no true condition and no else
    /// branch is undefined. The result type widens in argument order.
    Algo,
    /// Another condition in the same `AlgoIf` call.
    AlgoNext,
    /// `Operation.IF_ELSE`, a function with one condition in `x` that
    /// reads no object, and an else branch: an undefined condition gives
    /// `NaN`. A condition that reads an object is a helper function whose
    /// value is a defined boolean (`CmdIf.wrap`), so it is [`IfMode::List`].
    Else,
    /// `Operation.IF` and `IF_LIST`, a function with conditions in `x`:
    /// the first true condition picks its branch, an undefined one is
    /// skipped; otherwise the else branch or `NaN`.
    List,
    /// Another condition in the same `IF_LIST`.
    ListNext,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Un {
    Factorial,
    Sin,
    Cos,
    Tan,
    Csc,
    Sec,
    Cot,
    Sinh,
    Cosh,
    Tanh,
    Csch,
    Sech,
    Coth,
    Asin,
    Acos,
    Atan,
    /// `asind` (also `arcsind`, `sin^-1 x`): the inverse function that
    /// gives an angle.
    AsinD,
    AcosD,
    AtanD,
    Asinh,
    Acosh,
    Atanh,
    Sqrt,
    Cbrt,
    Abs,
    Length,
    Sgn,
    /// Fractional part toward zero, including for negative numbers.
    FractionalPart,
    Floor,
    Ceil,
    Round,
    Exp,
    Ln,
    Log10,
    Log2,
    Gamma,
    /// `erf(x)`: the error function.
    Erf,
    /// `psi(x)`: the digamma function.
    Psi,
    /// `Dirac(x)`: infinity at zero and zero elsewhere.
    Dirac,
    /// `Heaviside(x)`: zero below zero and one from zero on.
    Heaviside,
    /// `sinIntegral(x)`: the sine integral (`Operation.SI`).
    Si,
    /// `cosIntegral(x)`: the cosine integral (`Operation.CI`).
    Ci,
    /// `expIntegral(x)`: the exponential integral (`Operation.EI`).
    Ei,
    /// `zeta(x)`: the Riemann zeta function (`Operation.ZETA`).
    Zeta,
    /// `LambertW(x)`: the principal branch of the Lambert W function.
    LambertW,
    X,
    Y,
    Z,
    /// `real(z)`: the real part, a number (`Operation.REAL`).
    Real,
    /// `imaginary(z)`: the imaginary part, a number (`Operation.IMAGINARY`).
    Imaginary,
    /// `conjugate(z)` (`Operation.CONJUGATE`).
    Conjugate,
    /// `arg(z)`: the argument, an angle (`Operation.ARG`).
    Arg,
    /// `alt(z)`: the altitude, an angle that is 0 in the plane
    /// (`Operation.ALT`).
    Alt,
    /// `¬a` or `!a`.
    Not,
}

/// The five financial commands of `AlgoFinancial`: which of the five
/// values the fundamental equation is solved for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Finance {
    Rate,
    Periods,
    Payment,
    PresentValue,
    FutureValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    RootPow,
    Atan2,
    /// `atan2d(y, x)`: the angle of `(x, y)`, in degrees (`ARCTAN2D`).
    Atan2D,
    /// `log(b, x)`: the base comes first.
    LogB,
    Round2,
    /// Number of terms in a fold whose expression is independent of the index.
    FoldCount,
    /// The commands of two numbers (see [`commands`]).
    Mod,
    /// `Div`, the integer quotient.
    IntDiv,
    Gcd,
    Lcm,
    CommonDenominator,
    Max,
    Min,
    /// `nCr(n, r)`, the binomial coefficient (`MyMath.binomial`).
    Ncr,
    /// `nPr(n, r)`, the number of permutations (`AlgoNpR.nPr`).
    Npr,
    /// `polygamma(m, x)`: the digamma function for the order 0 and the
    /// trigamma function for the order 1.
    Polygamma,
    /// `gamma(a, x)`: the lower incomplete gamma function.
    GammaIncomplete,
    /// `LambertW(x, branch)` (`Operation.LAMBERTW` with a branch).
    LambertW,
    /// `gammaRegularized(a, x)`: the regularized lower incomplete gamma
    /// function.
    GammaRegularized,
    /// `beta(a, b)`: the beta function.
    Beta,
    /// `<`, `>`, `<=`, `>=`: numbers compared with the tolerance 1e-8.
    Less,
    Greater,
    LessEqual,
    GreaterEqual,
    /// `==` and `!=`: numbers, or points and vectors coordinate by
    /// coordinate, equal within 1e-8.
    Equal,
    NotEqual,
    /// `&&` (also what a chain such as `1 < a < 3`, `{1} ⊆ l ⊆ m` or
    /// `g ∥ h ⟂ k` joins its comparisons with, `AND_INTERVAL`), `||`, `⊕`
    /// and `->`.
    And,
    Or,
    Xor,
    Implies,
    /// `∈`: whether the left value equals an element of the right list
    /// (`MyList.isElementOf`).
    Element,
    /// `⊆` and `⊂`, chained like the comparisons (`MyList.listContains`,
    /// `listContainsStrict`).
    Subset,
    SubsetStrict,
    /// `\`, the set difference of two lists (`MyList.setDifference`),
    /// looser than a sum and tighter than `∈`.
    SetDifference,
    /// `∥` (`Operation.PARALLEL`): `GeoLine.isParallel` of two lines,
    /// segments or rays; `⟂` (`PERPENDICULAR`): `GeoLine.isPerpendicular`.
    /// Both chain with the comparisons.
    Parallel,
    Perpendicular,
    /// `⊗` (`VECTORPRODUCT`): the vector product of two vectors or points,
    /// a number (`GeoVec2D.vectorProduct`). It binds like a product.
    VectorProduct,
}

impl Bin {
    /// Whether this is one of the commands of two numbers.
    fn is_command(self) -> bool {
        commands::is_binary_command(self)
    }

    /// Whether this compares two values.
    fn is_comparison(self) -> bool {
        matches!(
            self,
            Bin::Less
                | Bin::Greater
                | Bin::LessEqual
                | Bin::GreaterEqual
                | Bin::Equal
                | Bin::NotEqual
        )
    }

    /// Whether this joins two booleans.
    fn is_logic(self) -> bool {
        matches!(self, Bin::And | Bin::Or | Bin::Xor | Bin::Implies)
    }

    /// Whether this tests lists and gives a boolean: `∈`, `⊆` and `⊂`
    /// (`Operation.IS_ELEMENT_OF`, `IS_SUBSET_OF`, `IS_SUBSET_OF_STRICT`).
    fn is_set_test(self) -> bool {
        matches!(self, Bin::Element | Bin::Subset | Bin::SubsetStrict)
    }

    /// Whether this tests two lines and gives a boolean: `∥` and `⟂`
    /// (`Operation.PARALLEL`, `PERPENDICULAR`).
    fn is_line_test(self) -> bool {
        matches!(self, Bin::Parallel | Bin::Perpendicular)
    }
}

/// Static type of a node: a number with its angle dimension (GeoGebra's
/// `angleDim`; 1 for an angle), a point or vector, a complex number, or a
/// boolean. A boolean is also a number, 1 or 0, wherever a number is
/// expected (`MyBoolean` is a `NumberValue`). A complex number is a
/// `GeoVec2D` in the coordinate style `COORD_COMPLEX`: it results from the
/// imaginary unit, from a point in that style, and from the operations
/// GeoGebra evaluates as complex arithmetic (a division or a power with a
/// point, the functions of a point); the object it defines is always a
/// point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ty {
    Num(i8),
    Vec,
    Complex,
    Bool,
    Function,
    Text,
    List(Elem),
    Object,
}

/// The type of the elements of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Elem {
    Num,
    /// Points and vectors.
    Vec,
    /// Complex numbers (see [`Ty::Complex`]).
    Complex,
    Bool,
    Function,
    Text,
    List,
    /// Named geometric objects.
    Object,
    /// No element: `{}`.
    Empty,
    /// Elements of different types, such as `{1, (1, 2)}`.
    Any,
}

/// The last result of an expression, with infinities kept: GeoGebra keeps
/// them in a dependent number (`1/(1/0)` is 0) and in the coordinates of a
/// vector, which shows as undefined. A boolean is kept as 1 or 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Raw {
    Num(f64),
    Vec(f64, f64),
    /// A complex number: a point in the coordinate style `COORD_COMPLEX`.
    Complex(f64, f64),
    /// Homogeneous coordinates from a projective point transform.
    Homogeneous([f64; 3]),
    /// A defined list of this many elements, kept in the entry.
    List(u32),
    /// A defined curve of this parameter range, whose copied element the
    /// entry keeps (see [`element_slot`]).
    Curve(f64, f64),
}

impl Raw {
    /// Bit equality, so that a change from `∞` to `NaN` or from `0` to `-0`
    /// still reaches the children.
    fn same(self, other: Raw) -> bool {
        match (self, other) {
            (Raw::Num(a), Raw::Num(b)) => a.to_bits() == b.to_bits(),
            (Raw::Vec(a, b), Raw::Vec(c, d)) | (Raw::Complex(a, b), Raw::Complex(c, d)) => {
                a.to_bits() == c.to_bits() && b.to_bits() == d.to_bits()
            }
            (Raw::Homogeneous(a), Raw::Homogeneous(b)) => {
                a.map(f64::to_bits) == b.map(f64::to_bits)
            }
            (Raw::List(a), Raw::List(b)) => a == b,
            (Raw::Curve(a, b), Raw::Curve(c, d)) => {
                a.to_bits() == c.to_bits() && b.to_bits() == d.to_bits()
            }
            _ => false,
        }
    }
}

/// What GeoGebra's number object of a constant node is: a `MySpecialDouble`
/// (a literal or a named constant, with the decimal it was written as, see
/// [`decimal`]) or, by default, a plain `MyDouble` that the parser made.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Lit {
    #[default]
    Plain,
    // XML definitions preserve the spelling of input literals, including
    // trailing zeros that the exact decimal representation normalizes away.
    Special(Option<Dec>, Option<std::sync::Arc<str>>),
    Angle(std::sync::Arc<str>),
    Text(std::sync::Arc<str>),
    /// The names of the local variables of a command, on its node: they are
    /// printed, while the tree knows a variable by its place alone.
    Variables(std::sync::Arc<str>),
    /// A named function used as an operand, as opposed to an explicit
    /// application at the heading's variable.
    FunctionOperand,
    /// A free variable inside a sum, resolved after the call is typed.
    FoldParameter(&'static str),
    /// A coordinate which the step parser tentatively reads as
    /// multiplication. Its own variable cannot bind the expression.
    StepProduct(Un, u32),
    /// Original operands before a literal Sum or Product of anonymous
    /// functions was lowered into scalar additions or multiplications.
    StepFold(std::sync::Arc<[u32]>),
    /// An inner binary operation introduced when lowering a longer
    /// literal fold. Only the complete fold resolves its variables.
    StepFoldPart,
    /// Length of the initial run of function operands in a point
    /// step's list literal. A scalar ends a multivariable fold.
    StepFunctionPrefix(u32),
    /// The reference chose FunctionNvarFold at the first read.
    StepNVarFold,
    /// Initial class of a fold represented by a scalar expression.
    StepFoldClass(Kind),
    /// A FunctionVariable retained by the XML reader after a command
    /// provided a different parameter. The old symbol has value zero.
    DetachedParameter(std::sync::Arc<str>),
    /// Unbracketed product with pi to the left of a division.
    /// StringTemplate.divideString distinguishes -π/2 from (-π)/2.
    PiNumerator,
    /// The left factor of the linear expression built by GeoLine.
    LineSlope {
        keep_zero: bool,
    },
    /// A FunctionVariable wrapped in the derivative's square rule.
    WrappedVariable,
    /// A coefficient that inherits the nondigit spelling of a named constant.
    NondigitNumber,
    /// Marks the `AND_INTERVAL` node that joins two links of a comparison
    /// chain (`1 < a < 3`, `{1} ⊆ l ⊆ m`), which prints as a chain.
    Chain,
}

impl Lit {
    fn special(&self) -> bool {
        matches!(self, Self::Special(..))
    }

    fn decimal(&self) -> Option<&Dec> {
        match self {
            Self::Special(decimal, _) => decimal.as_ref(),
            _ => None,
        }
    }
}

/// A number, text or polynomial result can store one additional value.
/// Keeping the variants together avoids enlarging ordinary expression entries.
#[derive(Clone, Default, PartialEq)]
enum StoredExtra {
    #[default]
    None,
    Double,
    Decimal(Dec),
    Text(Box<TextResult>),
    Polynomial(Vec<f64>),
    Cas(std::sync::Arc<cas::FunctionResult>),
}

impl StoredExtra {
    fn exact(&self) -> Option<eval::Exact> {
        match self {
            Self::Double => Some(eval::Exact::Double),
            Self::Decimal(d) => Some(eval::Exact::Dec(d.clone())),
            _ => None,
        }
    }
}

impl From<Option<eval::Exact>> for StoredExtra {
    fn from(exact: Option<eval::Exact>) -> Self {
        match exact {
            None => Self::None,
            Some(eval::Exact::Double) => Self::Double,
            Some(eval::Exact::Dec(d)) => Self::Decimal(d),
        }
    }
}

#[derive(Clone, PartialEq)]
struct TextResult {
    text: Option<String>,
    presentation: crate::kernel::text::TextPresentation,
    invalid_transform_list: bool,
}

#[derive(Clone, Copy)]
struct FunctionInterval {
    bounds: [u32; 2],
    range: Option<[f64; 2]>,
    defined: bool,
}

#[derive(Clone)]
struct TransformActive {
    index: Option<u32>,
    // Removing a list slot leaves the algorithm's active object alive.
    detached: Option<Box<Slot>>,
}

#[derive(Clone)]
struct TransformOutput {
    len: u32,
    items: Vec<Slot>,
    active: TransformActive,
}

type NestedTransforms = std::collections::BTreeMap<u32, TransformOutput>;

/// The variable a function prints where it is not `x`; a function of several
/// has their names.
#[derive(Clone, Debug, PartialEq)]
enum Variable {
    Named(Box<str>),
    /// A nested command supplies its current parameter at creation and again
    /// on a file read. Updates in between preserve the original spelling.
    Command {
        node: u32,
        name: Box<str>,
    },
    /// The one of the first function the tree reads.
    Read,
}

/// AlgoFrequencyTable sets its LaTeX flag after computing its initial
/// string. The first update switches templates, including an update
/// caused by loading a file or restoring an undo step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FrequencyTemplate {
    Initial,
    FirstResult,
    Updated,
}

/// A full call sets all FunctionVariables. Desktop's two-coordinate
/// evaluate(x, y) sets only the first two. Remember the remaining values
/// on the reader so temporary evaluations and rollback cannot mutate an
/// unrelated function.
#[derive(Default)]
struct FunctionCalls {
    revision: u64,
    tails: std::collections::BTreeMap<Id, Box<[f64]>>,
}

#[derive(Clone)]
pub(crate) struct Entry {
    frequency_template: Option<FrequencyTemplate>,
    pub(crate) nodes: Vec<Node>,
    lits: Vec<Lit>,
    tys: Vec<Ty>,
    pub(crate) root: u32,
    parents: Vec<Id>,
    /// Whether this is a function.
    function: bool,
    /// Whether a one-variable function uses the vertical coordinate.
    function_of_y: bool,
    /// The name used by a Cartesian curve's coordinate function.
    curve_parameter: Option<Box<str>>,
    /// The variable of a function defined with another one than `x`
    /// (`f(t) = t^2`); the tree reads it as [`Node::Var`] all the same.
    variable: Option<Variable>,
    /// Explicit domain of a function loaded from a legacy Function command.
    interval: Option<FunctionInterval>,
    guard: GraphGuard,
    /// Whether a function's tree requires checking its branches or transforms
    /// to decide whether it is defined (see [`inputs_defined`]).
    checks_branches: bool,
    expands_body: bool,
    /// Whether the expression contains a separate AlgoIf predecessor.
    pub(crate) has_if_algorithm: bool,
    /// Whether the tree has a scalar distribution command that keeps a
    /// distribution between computes, so that the commands of an untaken
    /// `If` branch compute too (see `Ctx::conditional`).
    keeps_distributions: bool,
    /// Scalar distribution helpers whose inputs read no local parameter.
    distribution_helpers: Box<[u32]>,
    sequence_distributions: Box<[u32]>,
    /// What the random commands of the tree drew.
    draws: draws::Draws,
    /// Whether this tree or an applied function needs an expression work meter.
    inverts: bool,
    /// The objects named in the tree (a function's inputs).
    inputs: Vec<Id>,
    has_cell_lookup: bool,
    tool_cells: Option<std::sync::Arc<[(crate::spreadsheet::Address, Id)]>>,
    /// The last result; for a function, 0 when it is defined and `NaN`
    /// when not.
    raw: Raw,
    extra: StoredExtra,
    graph_rewrites: cas::graph::Rewrites,
    // Preserve the definition for file reads and initial argument tracking.
    // Calculus and polynomial readers need the substituted value tree.
    expanded_body: Option<std::sync::Arc<Entry>>,
    /// Whether the tree has a list in it, which its evaluation builds in a
    /// scratch buffer.
    lists: bool,
    /// The elements of a list result (see [`list`]).
    items: Vec<Slot>,
    list_canvas_drawable: bool,
    list_value_revision: u64,
    calls: Option<std::sync::Arc<FunctionCalls>>,
    list_type: Option<Kind>,
    /// Source of a literal list whose items a spreadsheet fill can copy.
    literal_list_source: Option<Box<str>>,
    root_transform: Option<TransformActive>,
    nested_transforms: NestedTransforms,
    coordinate_layout: Option<list::CoordinateLayout>,
    depth: u32,
    cost: u64,
    pub(crate) vars: u64,
    /// Whether a dependent can outlive this tree: the record of a calculus
    /// function changes with its source, and a line with its definition
    /// (see `eval::Ctx::enter`).
    pub(crate) grows: bool,
    /// The operands the symbolic prover replaced with segments, by node
    /// index, with the endpoints of each (see [`replace_distance_operands`]).
    segment_operands: Vec<(u32, [Id; 2])>,
    /// The command nodes of this tree that went undefined for good.
    stuck: Stuck,
    list_history: ListHistory,
    /// The distributions its scalar distribution commands keep.
    distributions: distributions::Distributions,
}

/// Nodes of algorithms that fill their result after an invalid input
/// without marking it defined again (`AlgoSVD` and `AlgoIdentity`).
/// A replacement definition starts with a fresh tree.
#[derive(Default)]
pub(crate) struct Stuck(std::sync::Mutex<Vec<u32>>);

impl Stuck {
    fn nodes(&self) -> std::sync::MutexGuard<'_, Vec<u32>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn contains(&self, node: u32) -> bool {
        self.nodes().contains(&node)
    }

    pub(super) fn insert(&self, node: u32) {
        let mut nodes = self.nodes();
        if !nodes.contains(&node) {
            nodes.push(node);
        }
    }
}

impl Clone for Stuck {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.nodes().clone()))
    }
}

/// A list helper owns its copied elements even when its defined flag is
/// cleared. Arithmetic needs the element kinds but never their old values.
/// Transpose also keeps its prior flag when clearing an empty result.
#[derive(Clone, Debug, Default)]
pub(crate) struct ListRecords {
    shapes: std::collections::HashMap<u32, std::sync::Arc<[list::ListShape]>>,
    elements: usize,
    invalid_transposes: std::collections::HashSet<u32>,
    x_moment_kinds: std::collections::HashMap<u32, Kind>,
    matrix_products: std::collections::HashMap<u32, bool>,
    revision: u64,
}

#[derive(Default)]
struct ListHistory(std::sync::Mutex<ListRecords>);

impl ListHistory {
    fn records(&self) -> std::sync::MutexGuard<'_, ListRecords> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Clone for ListHistory {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.records().clone()))
    }
}

pub(crate) fn list_records(c: &Construction, d: ExprDef) -> ListRecords {
    entry(c, d).list_history.records().clone()
}

pub(crate) fn list_record_revision(c: &Construction, d: ExprDef) -> Option<u64> {
    let e = entry(c, d);
    e.lists.then(|| e.list_history.records().revision)
}

pub(crate) fn restore_list_records(c: &Construction, d: ExprDef, records: ListRecords) {
    *entry(c, d).list_history.records() = records;
}

pub(crate) fn reset_list_records(c: &Construction, d: ExprDef) -> bool {
    let e = entry(c, d);
    if !e.lists {
        return false;
    }
    let mut records = e.list_history.records();
    if records.shapes.is_empty() && records.invalid_transposes.is_empty() {
        return false;
    }
    *records = ListRecords {
        revision: records.revision.wrapping_add(1),
        ..ListRecords::default()
    };
    true
}

pub(crate) fn has_transform_outputs(c: &Construction, d: ExprDef) -> bool {
    let e = entry(c, d);
    e.root_transform.is_some() || !e.nested_transforms.is_empty()
}

pub(crate) fn has_retained_functions(c: &Construction, d: ExprDef) -> bool {
    if d.kind != Kind::List {
        return false;
    }
    let e = entry(c, d);
    !e.items.is_empty() && !matches!(e.raw, Raw::List(_)) && e.retains_function_items()
}

pub(crate) fn reset_retained_functions(c: &mut Construction, d: ExprDef) -> bool {
    if !has_retained_functions(c, d) {
        return false;
    }
    let e = &mut c.exprs.entries[d.index as usize];
    e.items.clear();
    e.list_canvas_drawable = false;
    e.list_value_revision = new_list_value_revision();
    true
}

pub(crate) fn reset_transform_outputs(c: &mut Construction, d: ExprDef) -> bool {
    let e = &mut c.exprs.entries[d.index as usize];
    let had_outputs = e.root_transform.take().is_some() || !e.nested_transforms.is_empty();
    e.nested_transforms.clear();
    had_outputs
}

pub(crate) fn reset_transpose_flags(c: &Construction, d: ExprDef) -> bool {
    let e = entry(c, d);
    if !e.lists {
        return false;
    }
    let mut records = e.list_history.records();
    if records.invalid_transposes.is_empty() {
        return false;
    }
    records.invalid_transposes.clear();
    records.revision = records.revision.wrapping_add(1);
    true
}

fn body_root(nodes: &[Node], root: u32) -> u32 {
    match nodes[root as usize] {
        Node::SystemFunction(_, inner) => inner,
        _ => root,
    }
}

impl Entry {
    fn indexes_conic(&self) -> bool {
        matches!(
            self.nodes[self.root as usize],
            Node::ListOp(ListOp::ObjectIndex(Some(Kind::Circle | Kind::Conic)), ..)
        )
    }

    /// Whether the root copies an object directly or selects one from a list.
    pub(crate) fn copies_element(&self) -> bool {
        match self.nodes[self.root as usize] {
            Node::ItemObject(_) => true,
            Node::Iteration {
                collect: false,
                kind: Some(_),
                ..
            } => true,
            Node::ListOp(ListOp::Element(Some(kind)) | ListOp::ObjectIndex(Some(kind)), ..) => {
                list::is_element_object(kind)
            }
            Node::ListOp(ListOp::SelectedElement(kind), ..) => list::is_element_object(kind),
            _ => false,
        }
    }

    fn retains_function_items(&self) -> bool {
        self.root_ty() == Ty::List(Elem::Function)
            && matches!(
                self.nodes[self.root as usize],
                Node::ListOp(ListOp::First | ListOp::Last, ..)
            )
    }

    fn kept_list_shape(&self, node: u32) -> Option<std::sync::Arc<[list::ListShape]>> {
        self.list_history
            .records()
            .shapes
            .get(&node)
            .cloned()
            .or_else(|| {
                // AlgoTake starts with an empty GeoList before its first update.
                matches!(self.nodes[node as usize], Node::Call(CallOp::Take, ..))
                    .then(std::sync::Arc::default)
            })
    }

    fn evaluate_interval(&self, c: &Construction) -> Option<FunctionInterval> {
        let mut interval = self.interval?;
        let [min, max] = interval
            .bounds
            .map(|bound| sample_subtree(c, self, bound, 0.0));
        interval.defined = min <= max;
        // AlgoFunctionInterval keeps the previous domain when bounds reverse.
        if min.partial_cmp(&max) != Some(std::cmp::Ordering::Greater) {
            interval.range = interval.defined.then_some([min, max]);
        }
        Some(interval)
    }

    fn new(c: &Construction, p: parse::Parsed, function: bool) -> Self {
        let multivariate = matches!(p.nodes[p.root as usize], Node::SystemFunction(..));
        let checks_branches = p.nodes.iter().any(|n| match *n {
            Node::ListOp(ListOp::Sum | ListOp::Product, list, _)
                if p.tys[list as usize] == Ty::List(Elem::Function) =>
            {
                function
            }
            Node::Probability(..) => function || multivariate,
            _ => {
                function
                    && matches!(
                        n,
                        Node::If(..)
                            | Node::Inverse(_)
                            | Node::Dilate(..)
                            | Node::PolynomialPart(..)
                            | Node::Cas(..)
                            | Node::Un(Un::Length, _)
                    )
            }
        });
        let inverts = p.nodes.iter().any(|node| match *node {
            Node::Inverse(_) | Node::Cas(..) | Node::Apply2(..) | Node::ApplyN(..) => true,
            Node::Apply(f, _) => {
                // A redefined line or conic can acquire a different equation body,
                // and the record of a calculus function changes with its
                // source. Meter their expansion even if the parsed tree
                // was small.
                function && evaluatable::is_evaluatable(c.kind(f))
                    || function_tree_grows(c, f)
                    || matches!(c.def(f), Def::Expr(d) if entry(c, d).inverts)
            }
            _ => false,
        });
        let reads_list = reads_list(&p.nodes, &p.tys);
        // a set test scans its list at every sample
        let inverts = inverts || function && reads_list;
        // a function builds no list of its own: each set test has a scratch
        let lists = reads_list && !(function && scalar_function_body(&p.nodes, &p.tys));
        let has_if_algorithm = !function
            && p.nodes
                .iter()
                .any(|node| matches!(node, Node::If(IfMode::Algo | IfMode::AlgoNext, ..)));
        let keeps_distributions = p.nodes.iter().any(|node| {
            matches!(node, Node::Probability(op, ..) if commands::probability::kept_distribution(*op).is_some())
        });
        let distribution_helpers = if keeps_distributions
            && (function
                || multivariate
                || p.nodes.iter().any(|node| matches!(node, Node::Seq(..))))
        {
            distributions::scalar_helpers(&p.nodes)
        } else {
            Box::default()
        };
        let sequence_distributions = if keeps_distributions {
            distributions::sequence_distributions(&p.nodes)
        } else {
            Box::default()
        };
        let has_cell_lookup = p
            .nodes
            .iter()
            .any(|node| matches!(node, Node::CellLookup(..)));
        let frequency_template = p
            .nodes
            .iter()
            .any(|node| matches!(node, Node::TextCmd(TextOp::FrequencyTable, ..)))
            .then_some(FrequencyTemplate::Initial);
        let mut e = Entry {
            frequency_template,
            stuck: Stuck::default(),
            list_history: ListHistory::default(),
            distributions: distributions::Distributions::default(),
            draws: draws::Draws::new(
                p.nodes
                    .iter()
                    .any(|node| matches!(node, Node::Random(..) | Node::RandomList(..))),
            ),
            checks_branches,
            expands_body: function
                && p.nodes
                    .iter()
                    .any(|node| matches!(node, Node::Apply2(..) | Node::ApplyN(..))),
            expanded_body: None,
            has_if_algorithm,
            has_cell_lookup,
            tool_cells: has_cell_lookup
                .then(|| c.tool_cells().map(Into::into))
                .flatten(),
            keeps_distributions,
            distribution_helpers,
            sequence_distributions,
            inverts,
            lists,
            items: Vec::new(),
            list_canvas_drawable: true,
            list_value_revision: 0,
            calls: None,
            list_type: None,
            literal_list_source: None,
            root_transform: None,
            nested_transforms: NestedTransforms::new(),
            coordinate_layout: None,
            interval: None,
            guard: GraphGuard::Static,
            nodes: p.nodes,
            lits: p.lits,
            tys: p.tys,
            root: p.root,
            parents: p.parents,
            function,
            function_of_y: false,
            curve_parameter: None,
            variable: None,
            inputs: p.inputs,
            raw: Raw::Num(f64::NAN),
            extra: StoredExtra::None,
            graph_rewrites: None,
            depth: p.depth,
            cost: p.cost,
            vars: p.vars,
            grows: false,
            segment_operands: Vec::new(),
        };
        e.graph_rewrites = cas::graph::initial(c, &e);
        e
    }

    /// The name the variable prints as.
    pub(crate) fn variable<'a>(&'a self, c: &'a Construction) -> &'a str {
        let mut entry = self;
        for _ in 0..parse::MAX_DEPTH {
            if let Some(name) = entry.curve_parameter.as_deref() {
                return name;
            }
            match &entry.variable {
                Some(Variable::Named(name) | Variable::Command { name, .. }) => return name,
                Some(Variable::Read) => {
                    match read_function(&entry.nodes).and_then(|f| function_object_entry(c, f)) {
                        Some(read) => entry = read,
                        None => break,
                    }
                }
                None => break,
            }
        }
        if entry.function_of_y {
            "y"
        } else {
            "x"
        }
    }

    /// Prints the variable as the function `source` does.
    pub(crate) fn take_variable(&mut self, c: &Construction, source: &Entry) {
        self.variable = match source.variable(c) {
            "x" => None,
            name => Some(Variable::Named(name.into())),
        };
    }

    fn text(&self) -> Option<&str> {
        match &self.extra {
            StoredExtra::Text(result) => result.text.as_deref(),
            _ => None,
        }
    }

    fn text_latex(&self) -> bool {
        matches!(&self.extra, StoredExtra::Text(result) if result.presentation.latex)
    }

    fn polynomial(&self) -> Option<&[f64]> {
        match &self.extra {
            StoredExtra::Polynomial(coefficients) => Some(coefficients),
            _ => None,
        }
    }

    fn body_root(&self) -> u32 {
        body_root(&self.nodes, self.root)
    }

    fn graph_rewrite(&self, node: u32) -> Option<&Option<cas::FunctionResult>> {
        self.graph_rewrites
            .as_ref()?
            .iter()
            .find_map(|(i, result)| (*i == node).then_some(result))
    }

    fn cas_root(&self) -> Option<(u32, cas::Op, u32, u32)> {
        let root = self.body_root();
        match self.nodes[root as usize] {
            Node::Cas(op, a, b) if op.is_function() => Some((root, op, a, b)),
            _ => None,
        }
    }

    pub(crate) fn cas_quotient(&self, i: u32) -> Option<&crate::cas::Quotient> {
        let StoredExtra::Cas(form) = &self.extra else {
            return None;
        };
        (self.cas_root()?.0 == i).then(|| form.quotient()).flatten()
    }

    /// The tree that the command at `i` answered with, where it has no
    /// exact quotient: `Expand` with Giac.
    pub(crate) fn cas_tree(&self, i: u32) -> Option<&Entry> {
        let StoredExtra::Cas(form) = &self.extra else {
            return None;
        };
        (self.cas_root()?.0 == i).then(|| form.tree()).flatten()
    }

    pub(crate) fn root_ty(&self) -> Ty {
        self.tys[self.root as usize]
    }
}

/// The expression trees of one construction.
#[derive(Default)]
pub(crate) struct Table {
    entries: Vec<Entry>,
    /// After an XML read all full calls have just run in construction
    /// order. Later live updates take precedence over that order.
    calls_at_read: u64,
    has_full_calls: bool,
    /// An edit may change arguments used once during creation of a body.
    edited_body_calls: bool,
    /// Removing a caller does not invoke the functions it used. Retain
    /// the last actual arguments until the next call or XML read.
    deleted_calls: Option<Box<FunctionCalls>>,
    /// The tree being added, the only one a new [`ExprDef`] may name.
    pending: Option<u32>,
    /// The exact decimals of free numbers that a decimal literal or a
    /// constant expression made and that were never changed since
    /// (`GeoNumeric.exactValue` with a constant definition), by object.
    free: Vec<Option<Dec>>,
    /// What `Fractions.getFraction` makes of the constant definition of a
    /// free number that was never changed since, by object: GeoGebra keeps
    /// that definition, which `ExpressionNode.isFraction` reads.
    free_fractions: Vec<Option<fraction::FreeFraction>>,
    /// Scratch buffers of list evaluations, kept so that a recompute does
    /// not allocate: the lists being built, and a list result before it is
    /// compared with the last one.
    arena: Vec<Slot>,
    out: Vec<Slot>,
    /// The objects the update in progress reaches, for armed distribution
    /// commands (see [`distributions`]).
    cascade: distributions::Cascade,
    /// Whether a distribution command may be armed.
    armed_distributions: bool,
    /// The objects whose expression held an armed distribution command when
    /// it last computed (see [`distributions`]), by index. One that no
    /// longer does is removed where the list is read.
    armed: Vec<usize>,
    /// See [`set_waiting_list`].
    waiting_list: Option<u32>,
    /// Whether the last update stepped a distribution state that depends
    /// on its history.
    distribution_history: bool,
}

/// An expression object's tree, owned: what [`Construction::expression`]
/// hands out and [`Construction::add_expression`] adds again. Like a
/// [`Def`], it names other objects by [`Id`], so it belongs in a
/// construction whose objects up to those ids are the same ones, such as a
/// rebuild of the construction it came from.
#[derive(Clone, Debug)]
pub struct Expression {
    kind: Kind,
    form: Form,
}

#[derive(Clone, Debug)]
enum Form {
    Tree {
        nodes: Vec<Node>,
        lits: Vec<Lit>,
        root: u32,
        angle_style: AngleStyle,
        function_of_y: bool,
        variable: Option<Variable>,
    },
    /// A free number with its exact decimal and its definition's fraction
    /// (see [`Table`]).
    Exact {
        def: Def,
        dec: Dec,
        fraction: Option<fraction::FreeFraction>,
    },
}

impl Expression {
    /// The kind of object the expression defines.
    pub fn kind(&self) -> Kind {
        self.kind
    }
}

impl Table {
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Drops the trees added after the first `len`, and what is known about
    /// the objects from `objects` on (see `Construction::rollback`).
    pub(crate) fn truncate(&mut self, len: usize, objects: usize) {
        self.entries.truncate(len);
        self.free.truncate(objects);
        self.armed.retain(|&i| i < objects);
        self.free_fractions.truncate(objects);
    }
}

/// Whether `name` is a built-in function such as `sqrt` or `x`.
pub(crate) fn is_function_name(name: &str) -> bool {
    names::is_builtin(name)
}

/// The canonical spelling of a command of two numbers written in any case.
pub(crate) fn two_number_command(name: &str) -> Option<&'static str> {
    commands::two_number_command(name)
}

/// The children of a node.
pub(crate) fn children(node: &Node) -> impl Iterator<Item = u32> {
    let mut fixed = [NONE; 6];
    let mut run = 0..0;
    match *node {
        Node::Tuple(a, b)
        | Node::Polar(a, b)
        | Node::Bin(_, a, b)
        | Node::ListOp(_, a, b)
        | Node::Algebra(_, a, b)
        | Node::PolynomialPart(_, a, b)
        | Node::Cas(_, a, b)
        | Node::Apply2(_, a, b) => {
            fixed[..2].copy_from_slice(&[a, b]);
        }
        Node::Un(_, a) | Node::Apply(_, a) | Node::Item(a) | Node::Inverse(a) | Node::Vector(a) => {
            fixed[0] = a;
        }
        Node::If(_, a, b, c)
        | Node::Range(a, b, c)
        | Node::Dilate(a, b, c)
        | Node::Transform(_, a, b, c)
        | Node::Extremum(_, a, b, c) => fixed[..3].copy_from_slice(&[a, b, c]),
        Node::BetaIncomplete { a, b, x, .. } => fixed[..3].copy_from_slice(&[a, b, x]),
        Node::Base { value, radix, .. } => fixed[..2].copy_from_slice(&[value, radix]),
        Node::Filter {
            list, condition, ..
        } => fixed[..2].copy_from_slice(&[list, condition]),
        Node::Defined(a, _)
        | Node::RootList(a)
        | Node::InequalityVertices(a)
        | Node::FunctionAsymptotes(a)
        | Node::VertexForm(a)
        | Node::SystemFunction(_, a) => fixed[0] = a,
        Node::Iteration {
            formula,
            initial,
            count,
            ..
        } => {
            fixed[..3].copy_from_slice(&[formula, initial, count]);
        }
        Node::Seq(a, b, c, d, _) => fixed[..4].copy_from_slice(&[a, b, c, d]),
        Node::Financial(_, args) => fixed.copy_from_slice(&args),
        Node::Probability(_, args) => fixed[..4].copy_from_slice(&args),
        Node::Random(_, args) => fixed[..2].copy_from_slice(&args),
        Node::RandomList(_, args) => fixed[..3].copy_from_slice(&args),
        Node::CellLookup(a, b, _) => fixed[..2].copy_from_slice(&[a, b]),
        Node::List(first, len)
        | Node::CellRange(first, len, _)
        | Node::TextCmd(_, first, len)
        | Node::ApplyN(_, first, len)
        | Node::Call(_, first, len) => run = first..first.saturating_add(len),
        _ => {}
    }
    fixed.into_iter().filter(|&c| c != NONE).chain(run)
}

/// Adds `by` to every child index of `node`, in place: the two sides of an
/// equation are parsed into one arena, so the nodes of the second keep
/// pointing at their children after they follow the first side's (see
/// [`equation`]). [`NONE`] stays.
pub(crate) fn shift_children(node: &mut Node, by: u32) {
    map_children(node, |child| child + by);
}

/// Adjusts child indices, including the start of each contiguous child run.
fn map_children(node: &mut Node, map: impl Fn(u32) -> u32) {
    let shift = |c: &mut u32| {
        if *c != NONE {
            *c = map(*c);
        }
    };
    match node {
        Node::Tuple(a, b)
        | Node::Polar(a, b)
        | Node::Bin(_, a, b)
        | Node::ListOp(_, a, b)
        | Node::Algebra(_, a, b)
        | Node::PolynomialPart(_, a, b)
        | Node::Cas(_, a, b)
        | Node::Apply2(_, a, b) => {
            shift(a);
            shift(b);
        }
        Node::Un(_, a) | Node::Apply(_, a) | Node::Item(a) | Node::Inverse(a) | Node::Vector(a) => {
            shift(a);
        }
        Node::If(_, a, b, c)
        | Node::Range(a, b, c)
        | Node::Dilate(a, b, c)
        | Node::Transform(_, a, b, c)
        | Node::Extremum(_, a, b, c) => {
            shift(a);
            shift(b);
            shift(c);
        }
        Node::BetaIncomplete { a, b, x, .. } => {
            shift(a);
            shift(b);
            shift(x);
        }
        Node::Base { value, radix, .. } => {
            shift(value);
            shift(radix);
        }
        Node::Filter {
            list, condition, ..
        } => {
            shift(list);
            shift(condition);
        }
        Node::Defined(a, _)
        | Node::RootList(a)
        | Node::InequalityVertices(a)
        | Node::FunctionAsymptotes(a)
        | Node::VertexForm(a)
        | Node::SystemFunction(_, a) => shift(a),
        Node::Iteration {
            formula,
            initial,
            count,
            ..
        } => {
            shift(formula);
            shift(initial);
            shift(count);
        }
        Node::Seq(a, b, c, d, _) => {
            shift(a);
            shift(b);
            shift(c);
            shift(d);
        }
        Node::CellLookup(a, b, _) => {
            shift(a);
            shift(b);
        }
        Node::List(first, _)
        | Node::CellRange(first, ..)
        | Node::TextCmd(_, first, _)
        | Node::ApplyN(_, first, _)
        | Node::Call(_, first, _) => shift(first),
        Node::Financial(_, args) => args.iter_mut().for_each(shift),
        Node::Probability(_, args) => args.iter_mut().for_each(shift),
        Node::Random(_, args) => args.iter_mut().for_each(shift),
        Node::RandomList(_, args) => args.iter_mut().for_each(shift),
        _ => {}
    }
}

/// Whether a node makes or reads a list, which a command does in GeoGebra.
fn is_list_node(node: &Node) -> bool {
    matches!(
        node,
        Node::List(..)
            | Node::CellRange(..)
            | Node::TextCmd(..)
            | Node::Item(_)
            | Node::ItemObject(_)
            | Node::ListOp(..)
            | Node::Range(..)
            | Node::Seq(..)
            | Node::RandomList(..)
            | Node::Call(..)
            | Node::Local(..)
            | Node::Filter { .. }
            | Node::Algebra(..)
            | Node::Extremum(..)
            | Node::RootList(..)
            | Node::InequalityVertices(..)
            | Node::FunctionAsymptotes(..)
            | Node::VertexForm(..)
            | Node::Iteration { .. }
            | Node::Base { .. }
            | Node::Apply2(..)
            | Node::ApplyN(..)
    )
}

/// Whether a tree makes or reads a list: a list node, or any subtree whose
/// type is a list, such as a list object read by `l - A`.
fn reads_list(nodes: &[Node], tys: &[Ty]) -> bool {
    nodes.iter().any(is_list_node) || tys.iter().any(|t| matches!(t, Ty::List(_)))
}

/// Whether the evaluator of functions refuses `parsed` for its lists.
pub(crate) fn reads_other_list(parsed: &Parsed) -> bool {
    !scalar_function_body(&parsed.nodes, &parsed.tys)
}

/// Whether the function `id` of two and more variables has a list in its
/// body, which gives no value there.
pub(crate) fn body_reads_list(c: &Construction, id: Id) -> bool {
    let Def::Expr(def) = c.def(id) else {
        return false;
    };
    let e = entry(c, def);
    c.kind(id) == Kind::FunctionNVar && !scalar_function_body(&e.nodes, &e.tys)
}

/// Both a single-variable and a multivariable function can evaluate
/// these trees without building a list outside the evaluator's scratch.
/// Calls like `h(x) = F(x, 1, 2)` store their arguments as an item run,
/// but the arguments and the result are scalars.
fn scalar_function_body(nodes: &[Node], tys: &[Ty]) -> bool {
    let is_list = |i: u32| matches!(tys[i as usize], Ty::List(_));
    nodes.iter().enumerate().all(|(i, node)| match node {
        Node::Bin(op, ..) if op.is_set_test() => true,
        Node::Apply2(..) | Node::ApplyN(..) => children(node).all(|child| !is_list(child)),
        Node::Obj(_) => true,
        Node::List(..) | Node::Item(_) => children(node).all(|child| !is_list(child)),
        Node::ListOp(ListOp::Sum | ListOp::Product, list, _)
            if tys[*list as usize] == Ty::List(Elem::Function) =>
        {
            true
        }
        // `Sum` and `Product` of an expression in `x` over a range
        // (`AlgoFoldExpression` of a function): numbers only
        Node::Call(CallOp::Fold | CallOp::SumFold, ..) | Node::Local(_, Elem::Num) => {
            !is_list(i as u32) && children(node).all(|child| !is_list(child))
        }
        node => {
            !is_list_node(node) && !is_list(i as u32) && children(node).all(|child| !is_list(child))
        }
    })
}

/// The commands that expressions compute themselves; `Length` and `Sum`
/// also of a list.
pub(crate) use commands::polynomial::division_list;

pub(crate) fn is_expression_command(name: &str) -> bool {
    commands::is_command(name)
        || matches!(name, "Cell" | "CellRange" | "Row" | "Column" | "ColumnName")
}

pub(crate) fn flexible_cell_dependency(
    c: &Construction,
    def: ExprDef,
    parent: Id,
    late: bool,
) -> bool {
    let e = entry(c, def);
    flexible_cell_read(
        e,
        parent,
        matches!(e.nodes[e.root as usize], Node::CellRange(..)),
        late,
    )
}

pub(crate) fn spreadsheet_watch_only(
    c: &Construction,
    def: ExprDef,
    parent: Id,
    remaining: &mut usize,
    late: bool,
) -> Result<bool, String> {
    let e = entry(c, def);
    crate::spreadsheet::charge(remaining, e.nodes.len())?;
    Ok(flexible_cell_read(e, parent, true, late))
}

fn flexible_cell_read(e: &Entry, parent: Id, range: bool, late: bool) -> bool {
    let mut watches = late;
    for node in &e.nodes {
        match *node {
            Node::CellWatch(id) if id == parent => watches = true,
            Node::CellItem(id) if id == parent && range => watches = true,
            Node::CellItem(id)
            | Node::Obj(id)
            | Node::ItemObject(id)
            | Node::FunctionObject(id)
            | Node::Apply(id, _)
            | Node::Apply2(id, ..)
            | Node::ApplyN(id, ..)
            | Node::Side(id, _)
            | Node::ObjectDefined(id)
            | Node::IntervalBound(_, id)
                if id == parent =>
            {
                return false
            }
            Node::Cmd(def, _) if def.parents().as_slice().contains(&parent) => return false,
            Node::Relation {
                objects,
                count,
                list,
            } if list == Some(parent) || objects[..usize::from(count)].contains(&parent) => {
                return false;
            }
            _ => {}
        }
    }
    watches
}

fn entry(c: &Construction, d: ExprDef) -> &Entry {
    &c.exprs.entries[d.index as usize]
}

pub(crate) fn contains_table_text(c: &Construction, def: ExprDef) -> bool {
    entry(c, def)
        .nodes
        .iter()
        .any(|node| matches!(node, Node::TextCmd(commands::text::TextOp::Table, ..)))
}

/// Types the trees of `readers` again, in evaluation order: the style of a
/// coordinate object they read, directly or through a list, makes it a
/// complex number or stops doing so. A tree that has no type any more keeps
/// its old one and evaluates to an undefined value, as the reference's
/// `MyError` at a recompute does.
pub(crate) fn retype(c: &mut Construction, readers: &[Id]) {
    for &id in readers {
        let trees: Vec<u32> = match c.def(id) {
            Def::Expr(d) => vec![d.index],
            Def::GeneralConic(crate::algo::general_conic::GeneralConicDef::CoefficientExpr {
                expression,
                ..
            }) => vec![expression.index],
            Def::Equation(d) => equation::trees(c, d),
            _ => continue,
        };
        for index in trees {
            let e = &c.exprs.entries[index as usize];
            let Ok((tys, ..)) = types::check_line_calls(c, &e.nodes, e.root, e.function) else {
                continue;
            };
            let lists =
                reads_list(&e.nodes, &tys) && !(e.function && scalar_function_body(&e.nodes, &tys));
            let e = &mut c.exprs.entries[index as usize];
            e.tys = tys;
            e.lists = lists;
        }
    }
}

/// Only differences between the live and file classes. The XML writer
/// must not put angleStyle on what a reader will create as a GeoNumeric.
pub fn changed_slider_classes(c: &Construction) -> std::collections::BTreeMap<Id, Kind> {
    let mut changed = std::collections::BTreeMap::new();
    for id in c.ids() {
        if let Some(source) = c.typed_slider_source(id) {
            let next = if is_angle_expression(c, source) {
                Kind::Angle
            } else {
                Kind::Number
            };
            if next != c.kind(id) {
                changed.insert(id, next);
            }
        }
    }
    if !changed.is_empty() {
        let mut readers: Vec<_> = c
            .ids()
            .filter(|&id| matches!(c.def(id),Def::Expr(d) if d.kind.is_number()))
            .collect();
        readers.sort_unstable_by_key(|&id| c.evaluation_rank(id));
        for id in readers {
            if let Some(next) =
                scalar_class_with_inputs(c, id, &changed).filter(|&next| next != c.kind(id))
            {
                changed.insert(id, next);
            }
        }
    }
    changed
}

/// Class of a scalar expression when its inputs still had their saved
/// classes. Only direct scalar references from the syntax tree can
/// explain a mismatch between the expression and the element tag.
pub fn scalar_class_with_inputs(
    c: &Construction,
    id: Id,
    inputs: &std::collections::BTreeMap<Id, Kind>,
) -> Option<Kind> {
    let Def::Expr(d) = c.def(id) else {
        return None;
    };
    let e = entry(c, d);
    if !d.kind.is_number()
        || !e
            .nodes
            .iter()
            .any(|node| matches!(node,Node::Obj(source) if inputs.contains_key(source)))
    {
        return None;
    }
    types::scalar_class(c, e, inputs)
}

/// The expression is read afresh when an assigned number or angle
/// changes class on file. Ordinary movement never changes the class.
pub(crate) fn scalar_after_read(c: &Construction, mut d: ExprDef) -> ExprDef {
    let e = entry(c, d);
    if d.kind.is_number() {
        if let Ty::Num(dimension) = e.tys[e.root as usize] {
            d.kind = if dimension == 1 {
                Kind::Angle
            } else {
                Kind::Number
            };
        }
    }
    d
}

/// `Construction::check` of an expression handle: only the tree being
/// added may be named, so a handle from another construction, or one that
/// an object already holds, is rejected.
pub(crate) fn check_handle(c: &Construction, d: ExprDef) -> Result<(), Error> {
    if c.exprs.pending == Some(d.index) {
        Ok(())
    } else {
        Err(Error::UnknownObject)
    }
}

/// The exact decimal of the free number `id`, if it has one.
pub(crate) fn free_decimal(c: &Construction, id: Id) -> Option<&Dec> {
    c.exprs.free.get(id.0).and_then(Option::as_ref)
}

/// `GeoNumeric.exactValue`: the decimal of a free number's literal, or,
/// through `AlgoDependentNumber`, that of the number a definition is (the
/// decimal from evaluating its definition).
pub(crate) fn exact_decimal(c: &Construction, id: Id) -> Option<&Dec> {
    let mut id = id;
    for _ in 0..MAX_DEPTH {
        if let Some(d) = free_decimal(c, id) {
            return Some(d);
        }
        let Def::Expr(def) = c.def(id) else {
            return None;
        };
        let e = entry(c, def);
        let Node::Obj(next) = e.nodes[e.root as usize] else {
            return match (&e.extra, c.value(id)) {
                (StoredExtra::Decimal(decimal), Value::Number(v)) if !math::is_integer(v) => {
                    Some(decimal)
                }
                _ => None,
            };
        };
        if next == id || !matches!(c.value(next), Value::Number(_)) {
            return None;
        }
        id = next;
    }
    None
}

fn set_free_decimal(c: &mut Construction, id: Id, d: Dec) {
    let free = &mut c.exprs.free;
    if free.len() <= id.0 {
        free.resize(id.0 + 1, None);
    }
    free[id.0] = Some(d);
}

/// Records the decimal of the free number `id` that a script line made from
/// the decimal literal `text` (a `MySpecialDouble`), and its fraction.
pub(crate) fn record_literal(c: &mut Construction, id: Id, text: &str) {
    if let (Some(value), Some(d)) = (plain_number(text), Dec::parse(text.trim())) {
        set_free_decimal(c, id, d);
        set_free_fraction(c, id, fraction::literal_fraction_of(text.trim(), value));
    }
}

/// The MySpecialDouble of an independent expression is still the exact
/// input after GeoNumeric.set clamps the displayed double.
pub(crate) fn record_slider_literal(c: &mut Construction, id: Id, text: &str) {
    if text.len() > MAX_SAVED_DEFINITION_BYTES {
        return;
    }
    if plain_number(text).is_some() {
        record_literal(c, id, text);
        return;
    }
    let Ok(parsed) = parse::parse_argument(c, text) else {
        return;
    };
    if !parsed.parents.is_empty() || parsed.uses_var || parsed.uses_y {
        return;
    }
    let entry = Entry::new(c, parsed, false);
    let ((raw, exact), fraction) = with_evaluation_budget(MAX_INDEPENDENT_WORK, || {
        (
            eval::root(c, &entry, None),
            fraction::tree_fraction(c, &entry, entry.root),
        )
    });
    if let (Raw::Num(v), Some(exact)) = (raw, exact) {
        if let Some(decimal) = exact.get(v) {
            set_free_decimal(c, id, decimal.into_owned());
        }
    }
    set_free_fraction(c, id, fraction);
}

/// The longest saved definition whose fraction a free number keeps.
const MAX_SAVED_DEFINITION_BYTES: usize = 64 * 1024;

/// Records the fraction of the constant definition `text` that a saved
/// file gives the free number `id` beside its exact value (`<expression>`
/// before `<element>`), which `Fractions` reads as on input.
pub(crate) fn record_saved_definition(c: &mut Construction, id: Id, text: &str) {
    if !matches!(c.def(id), Def::Number(_) | Def::Angle(_))
        || text.len() > MAX_SAVED_DEFINITION_BYTES
    {
        return;
    }
    let Ok(parsed) = parse::parse(c, text) else {
        return;
    };
    if !parsed.parents.is_empty() {
        return;
    }
    let entry = function_entry(c, parsed);
    let fraction = fraction::tree_fraction(c, &entry, entry.root);
    set_free_fraction(c, id, fraction);
}

/// The fraction of the constant definition of the free number `id`.
pub(crate) fn free_fraction(c: &Construction, id: Id) -> Option<fraction::FreeFraction> {
    c.exprs.free_fractions.get(id.0).copied().flatten()
}

fn set_free_fraction(c: &mut Construction, id: Id, f: Option<fraction::FreeFraction>) {
    let fractions = &mut c.exprs.free_fractions;
    if f.is_some() && fractions.len() <= id.0 {
        fractions.resize(id.0 + 1, None);
    }
    if let Some(slot) = fractions.get_mut(id.0) {
        *slot = f;
    }
}

pub(crate) fn replace_free_decimal(
    c: &mut Construction,
    id: Id,
    decimal: Option<Dec>,
    fraction: Option<fraction::FreeFraction>,
) {
    if let Some(decimal) = decimal {
        set_free_decimal(c, id, decimal);
    } else {
        forget_decimal(c, id);
    }
    set_free_fraction(c, id, fraction);
}

/// Forgets the exact decimal and the definition's fraction of a free number
/// that is being changed (`GeoNumeric.setValue`); whether it had either.
pub(crate) fn forget_decimal(c: &mut Construction, id: Id) -> bool {
    let fraction = c
        .exprs
        .free_fractions
        .get_mut(id.0)
        .and_then(Option::take)
        .is_some();
    c.exprs.free.get_mut(id.0).and_then(Option::take).is_some() || fraction
}

/// `GeoNumeric.setValue` also changes the number that a reference in
/// another expression reads. The algorithm itself remains available
/// for the next update of an input.
pub(crate) fn set_slider_result(c: &mut Construction, d: ExprDef, value: Value, computed: bool) {
    let entry = &mut c.exprs.entries[d.index as usize];
    entry.raw = Raw::Num(match value {
        Value::Number(v) => v,
        _ => f64::NAN,
    });
    if !computed && matches!(entry.extra, StoredExtra::Decimal(_) | StoredExtra::Double) {
        entry.extra = StoredExtra::None;
    }
}

/// `GeoElement.isIndependent`: made of constants, by no command.
pub(crate) fn independent_definition(c: &Construction, def: Def) -> bool {
    match def {
        Def::Expr(d) => inline::is_constant(c, d),
        Def::Equation(d) => equation::parents(c, d).is_empty(),
        Def::ImplicitCurve(index) => equation::implicit::parents(c, index).is_empty(),
        _ => def.is_free(),
    }
}

/// A command inside an expression becomes a separate algorithm in
/// Desktop. Its unnamed result is not among the labelled objects a
/// clipboard selection supplies to the outer expression.
pub fn reads_inline_command(c: &Construction, id: Id) -> bool {
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let e = entry(c, d);
    e.nodes
        .iter()
        .enumerate()
        .any(|(i, node)| i != e.root as usize && inline::is_command(node))
}

/// Equality of parsed definitions in different expression slots. Ignore
/// source formatting, but retain the literal spelling used by XML definitions.
pub(crate) fn same_definition(c: &Construction, a: Def, b: Def) -> bool {
    match (a, b) {
        (Def::Expr(a), Def::Expr(b)) if a.kind == b.kind && a.angle_style == b.angle_style => {
            let a = entry(c, a);
            let b = entry(c, b);
            a.root == b.root
                && a.nodes.len() == b.nodes.len()
                && a.nodes.iter().zip(&b.nodes).all(|(a, b)| {
                    // Both undefined literals print as '?' in the definition.
                    a == b || matches!((a, b), (Node::Num(x), Node::Num(y)) if x.is_nan() && y.is_nan())
                })
                && a.lits == b.lits
                && a.function_of_y == b.function_of_y
                && a.variable == b.variable
        }
        _ => a == b,
    }
}

/// A Shuffle algorithm reading a single named list, which stays attached
/// to that list when the same command is submitted again.
pub(crate) fn is_named_list_shuffle(c: &Construction, def: Def) -> bool {
    let Def::Expr(d) = def else {
        return false;
    };
    let tree = entry(c, d);
    matches!(
        tree.nodes[tree.root as usize],
        Node::RandomList(commands::random::RandomOp::Shuffle, [list, _, _])
            if matches!(tree.nodes[list as usize], Node::Obj(_))
    )
}

/// The tree of the expression object `id`, or the decimal of an exact free
/// number, if it is one of these.
pub(crate) fn expression(c: &Construction, id: Id) -> Option<Expression> {
    if id.0 >= c.len() {
        return None;
    }
    match c.def(id) {
        Def::Expr(d) => {
            let e = entry(c, d);
            Some(Expression {
                kind: d.kind,
                form: Form::Tree {
                    nodes: e.nodes.clone(),
                    lits: e.lits.clone(),
                    root: e.root,
                    angle_style: d.angle_style,
                    function_of_y: e.function_of_y,
                    variable: e.variable.clone(),
                },
            })
        }
        def @ (Def::Number(_) | Def::Angle(_)) => Some(Expression {
            kind: def.kind(),
            form: Form::Exact {
                def,
                dec: free_decimal(c, id)?.clone(),
                fraction: free_fraction(c, id),
            },
        }),
        _ => None,
    }
}

/// Adds the expression `e` as `name`, checking its tree against this
/// construction as a parsed line is checked. A tree that names a missing
/// object, an object of another kind, or a command whose arguments do not
/// fit is [`Error::UnknownObject`].
pub(crate) fn add_expression(
    c: &mut Construction,
    name: &str,
    e: &Expression,
) -> Result<Id, Error> {
    let (nodes, lits, root, angle_style, function_of_y, variable) = match &e.form {
        Form::Tree {
            nodes,
            lits,
            root,
            angle_style,
            function_of_y,
            variable,
        } => (nodes, lits, *root, *angle_style, *function_of_y, variable),
        Form::Exact { def, dec, fraction } => {
            let id = c.add(name, *def)?;
            set_free_decimal(c, id, dec.clone());
            set_free_fraction(c, id, *fraction);
            return Ok(id);
        }
    };
    let parsed = reparse(c, e.kind, nodes, lits, root).ok_or(Error::UnknownObject)?;
    let fits = matches!(
        (e.kind, parsed.tys[parsed.root as usize]),
        (
            Kind::Function | Kind::FunctionNVar | Kind::Number | Kind::Angle,
            Ty::Num(_)
        ) | (Kind::Boolean | Kind::Function, Ty::Bool)
            | (Kind::Point | Kind::Vector, Ty::Vec)
            | (Kind::Point, Ty::Complex)
            | (Kind::List, Ty::List(_))
            | (Kind::Text, Ty::Text)
    );
    if !fits {
        return Err(Error::UnknownObject);
    }
    let id = add_parsed(c, name, parsed, e.kind, angle_style, function_of_y)?;
    set_variable(c, id, variable.clone());
    Ok(id)
}

/// What [`parse::parse`] would have given for a tree, or `None` when the
/// tree does not fit this construction.
fn reparse(
    c: &Construction,
    kind: Kind,
    nodes: &[Node],
    lits: &[Lit],
    root: u32,
) -> Option<parse::Parsed> {
    let n = nodes.len();
    if root as usize >= n || lits.len() != n {
        return None;
    }
    let mut parents: Vec<Id> = Vec::new();
    let mut inputs: Vec<Id> = Vec::new();
    let mut read = |id: Id, input: bool| {
        if !parents.contains(&id) {
            parents.push(id);
        }
        if input && !inputs.contains(&id) {
            inputs.push(id);
        }
    };
    let mut uses_var = false;
    // the intersection hints are decided again for this construction, as
    // creation does: the tree's own may name objects that are not here
    let mut nodes = nodes.to_vec();
    for (i, node) in nodes.iter_mut().enumerate() {
        if children(node).any(|child| child as usize >= i) {
            return None;
        }
        match *node {
            Node::Obj(id)
            | Node::ObjectDefined(id)
            | Node::IntervalBound(_, id)
            | Node::FunctionObject(id) => {
                // the axes are no objects of the construction
                let axis = || ["xAxis", "yAxis"].iter().any(|axis| c.id(axis) == Some(id));
                (id.0 < c.len() || axis()).then_some(())?;
                read(id, true);
            }
            Node::CellItem(id) | Node::CellWatch(id) => {
                (id.0 < c.len()).then_some(())?;
                read(id, true);
            }
            Node::ItemObject(id) => {
                (id.0 < c.len()
                    && (list::object_kind(c.kind(id)) || c.kind(id) == Kind::FunctionNVar))
                    .then_some(())?;
                read(id, true);
                for p in list::object_parents(c, id) {
                    read(p, false);
                }
            }
            Node::Relation {
                objects,
                count,
                list,
            } => {
                if let Some(list) = list {
                    (list.0 < c.len() && c.kind(list) == Kind::List).then_some(())?;
                    read(list, true);
                }
                for &id in objects.get(..usize::from(count))? {
                    (id.0 < c.len()).then_some(())?;
                    read(id, true);
                }
            }
            Node::Side(eq, left) => {
                (eq.0 < c.len()
                    && matches!(
                        c.kind(eq),
                        Kind::Line | Kind::Circle | Kind::Conic | Kind::ImplicitCurve
                    ))
                .then_some(())?;
                read(eq, true);
                for &id in equation::side_parents(c, eq, left) {
                    read(id, true);
                }
            }
            Node::Apply2(f, ..) | Node::ApplyN(f, ..) => {
                (f.0 < c.len() && c.kind(f) == Kind::FunctionNVar).then_some(())?;
                read(f, true);
            }
            Node::Apply(f, _) => {
                (f.0 < c.len()
                    && (c.kind(f) == Kind::Function || evaluatable::is_evaluatable(c.kind(f))))
                .then_some(())?;
                read(f, true);
            }
            Node::Cmd(def, _) => {
                c.check(&def).ok()?;
                *node = Node::Cmd(def, crate::algo::intersect::hint(c, &def));
                for &p in def.parents().as_slice() {
                    read(p, false);
                }
                for p in crate::algo::intersect::hidden_parents(c, &def) {
                    read(p, false);
                }
                for p in crate::algo::vector::hidden_parents(c, &def) {
                    read(p, false);
                }
            }
            Node::Var => uses_var = true,
            _ => {}
        }
    }
    let (tys, depth, cost, vars) =
        types::check_line_calls(c, &nodes, root, kind == Kind::Function).ok()?;
    let r = root as usize;
    if depth[r] > parse::MAX_DEPTH || cost[r] > parse::MAX_COST {
        return None;
    }
    if uses_var && kind != Kind::Function && vars[r] != 0
        || kind == Kind::Function && !scalar_function_body(&nodes, &tys)
    {
        return None;
    }
    Some(parse::Parsed {
        nodes,
        lits: lits.to_vec(),
        tys,
        root,
        parents,
        inputs,
        uses_var,
        uses_y: false,
        depth: depth[r],
        cost: cost[r],
        vars: vars[r],
    })
}

/// Depth, cost and variable count of a function object's tree. A function
/// a calculus command made answers with the tree of its record, which
/// changes whenever its source does; a dependent parsed now is bounded
/// again at run time (see `eval::Ctx::budget`).
pub(crate) fn function_metrics(c: &Construction, f: Id) -> (u32, u64, u64) {
    if evaluatable::is_evaluatable(c.kind(f)) {
        return evaluatable::typed_body(c, f).map_or((1, 1, 1), |e| (e.depth, e.cost, e.vars));
    }
    match c.def(f) {
        Def::Expr(d) if entry(c, d).copies_element() => copied_function_metrics(c, f),
        Def::Expr(d) => {
            let e = entry(c, d);
            (e.depth, e.cost, e.vars)
        }
        Def::Calculus(d) if d.has_record() => c
            .calculus_record(f)
            .and_then(|record| record.tree.as_ref())
            .map_or((1, 1, 0), |e| (e.depth, e.cost, e.vars)),
        _ => (1, 1, 0),
    }
}

/// The metrics of a copy of a list element: the largest of every function
/// its list can hold, however its index moves.
fn copied_function_metrics(c: &Construction, copy: Id) -> (u32, u64, u64) {
    let mut seen = std::collections::HashSet::from([copy]);
    let mut pending = vec![copy];
    let mut most = (1, 1, 0);
    while let Some(id) = pending.pop() {
        match (c.def(id), c.kind(id)) {
            (Def::Expr(d), Kind::List) => {
                if let Node::Seq(body, ..) = entry(c, d).nodes[entry(c, d).root as usize] {
                    let e = entry(c, d);
                    if matches!(e.nodes[body as usize], Node::Call(CallOp::Lambda, ..)) {
                        most = (most.0.max(e.depth), most.1.max(e.cost), most.2.max(e.vars));
                    }
                }
            }
            (Def::Expr(d), Kind::Function) => {
                let e = entry(c, d);
                if !e.copies_element() {
                    most = (most.0.max(e.depth), most.1.max(e.cost), most.2.max(e.vars));
                    continue;
                }
            }
            // a function a calculus command made brings the tree of its record
            (Def::Calculus(d), Kind::Function) if d.has_record() => {
                if let Some(e) = c
                    .calculus_record(id)
                    .and_then(|record| record.tree.as_ref())
                {
                    most = (most.0.max(e.depth), most.1.max(e.cost), most.2.max(e.vars));
                }
                continue;
            }
            _ => {}
        }
        let inputs = c.read_ids(&c.def(id));
        pending.extend(
            inputs
                .into_iter()
                .filter(|&p| matches!(c.kind(p), Kind::Function | Kind::List) && seen.insert(p)),
        );
    }
    (most.0.saturating_add(1), most.1.saturating_add(1), most.2)
}

pub(crate) fn undefined_literal(c: &Construction, d: ExprDef) -> bool {
    let e = entry(c, d);
    matches!(e.nodes[e.root as usize], Node::Num(v) if v.is_nan())
}

/// The objects an expression object reads.
pub(crate) fn parents(c: &Construction, def: &Def) -> Vec<Id> {
    match *def {
        Def::Expr(d) => entry(c, d).parents.clone(),
        _ => Vec::new(),
    }
}

/// Objects directly read by an expression used as a command argument.
pub(crate) fn argument_parents(c: &Construction, text: &str) -> Vec<Id> {
    parse::parse_argument(c, text).map_or_else(|_| Vec::new(), |parsed| parsed.parents)
}

/// Objects named by the current input of a top-level ParseToNumber command.
pub(crate) fn parsed_number_inputs(c: &Construction, d: ExprDef) -> Option<Vec<Id>> {
    let e = entry(c, d);
    let Node::TextCmd(commands::text::TextOp::ParseToNumber, first, 1) = e.nodes[e.root as usize]
    else {
        return None;
    };
    let Node::Item(arg) = e.nodes[first as usize] else {
        return None;
    };
    let context = eval::Ctx::<false>::new(c, e, &eval::Env::None);
    let text = context.text(arg);
    Some(
        text.and_then(|source| {
            commands::text::strings::parse_nested(|| parse::parse_argument(c, &source).ok())
        })
        .map_or_else(Vec::new, |parsed| parsed.parents),
    )
}

pub(crate) fn clear_parsed_number(c: &mut Construction, d: ExprDef) {
    c.exprs.entries[d.index as usize].raw = Raw::Num(f64::NAN);
}

/// A lookup subscribes to its current addresses, including empty cells.
pub(crate) fn cell_lookup_addresses(
    c: &Construction,
    d: ExprDef,
) -> Option<Vec<crate::spreadsheet::Address>> {
    let entry = entry(c, d);
    if !entry.has_cell_lookup || entry.tool_cells.is_some() {
        return None;
    }
    Some(eval::cell_lookup_addresses(c, entry))
}

pub(crate) fn entry_parents(entry: &Entry) -> &[Id] {
    &entry.parents
}

/// An operand of a comparison as the symbolic prover reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operand {
    /// A named object.
    Object(Id),
    /// A segment between two points: a distance of two points, a segment
    /// object, or the segment the prover put in place of a distance.
    Segment([Id; 2]),
    /// A constant integer.
    Integer(i64),
    /// Anything else.
    Other,
}

/// The comparison at the root of a Boolean expression and its operands.
pub(crate) fn comparison(c: &Construction, boolean: Id) -> Option<(Bin, [Operand; 2])> {
    let Def::Expr(def) = c.def(boolean) else {
        return None;
    };
    let expr = entry(c, def);
    let Node::Bin(op, lhs, rhs) = expr.nodes[expr.root as usize] else {
        return None;
    };
    Some((op, [lhs, rhs].map(|side| operand(c, expr, side))))
}

/// The operand at node `index` of `expr`.
pub(crate) fn operand(c: &Construction, expr: &Entry, index: u32) -> Operand {
    if let Some(&(_, pair)) = expr.segment_operands.iter().find(|(n, _)| *n == index) {
        return Operand::Segment(pair);
    }
    let points = |a: Id, b: Id| c.kind(a) == Kind::Point && c.kind(b) == Kind::Point;
    match expr.nodes[index as usize] {
        Node::Obj(id) => match c.def(id) {
            Def::Distance(a, b) | Def::Segment(a, b) if points(a, b) => Operand::Segment([a, b]),
            _ => Operand::Object(id),
        },
        Node::Cmd(Def::Distance(a, b) | Def::Segment(a, b), _) if points(a, b) => {
            Operand::Segment([a, b])
        }
        Node::Num(v) if v.fract() == 0.0 && v.abs() < 1e15 => Operand::Integer(v as i64),
        _ => Operand::Other,
    }
}

/// The node tree of a Boolean expression, for the prover's translation of
/// arithmetic statements.
pub(crate) fn boolean_entry(c: &Construction, boolean: Id) -> Option<&Entry> {
    match c.def(boolean) {
        Def::Expr(def) => Some(entry(c, def)),
        _ => None,
    }
}

/// What the symbolic prover does to a Boolean it translates
/// (`DependentBooleanAdapter.getBotanaPolynomials`): each operand of the
/// root that is a distance of two points becomes a segment, an existing one
/// between the same points if the construction has one, otherwise a new one
/// whose length is never computed and stays 0. The change is permanent:
/// later updates of the Boolean compare those segments. Its parents stay
/// the same, so it is updated when the distances are.
pub(crate) fn replace_distance_operands(c: &mut Construction, boolean: Id) -> bool {
    let Def::Expr(def) = c.def(boolean) else {
        return false;
    };
    let expr = entry(c, def);
    let Node::Bin(_, lhs, rhs) = expr.nodes[expr.root as usize] else {
        return false;
    };
    let mut replaced = Vec::new();
    for side in [lhs, rhs] {
        let pair = match expr.nodes[side as usize] {
            Node::Obj(id) => match c.def(id) {
                Def::Distance(a, b) => [a, b],
                _ => continue,
            },
            Node::Cmd(Def::Distance(a, b), _) => [a, b],
            _ => continue,
        };
        if pair.iter().any(|&p| c.kind(p) != Kind::Point) {
            continue;
        }
        let existing = (0..c.len()).map(Id).find(|&id| {
            c.exists(id)
                && (c.side_endpoints(id)).is_some_and(|(a, b)| [a, b] == pair || [b, a] == pair)
        });
        let node = existing.map_or(Node::Num(0.0), Node::Obj);
        replaced.push((side, pair, node));
    }
    let changed = !replaced.is_empty();
    let e = &mut c.exprs.entries[def.index as usize];
    for (side, pair, node) in replaced {
        e.nodes[side as usize] = node;
        e.segment_operands.push((side, pair));
    }
    changed
}

/// A result of [`evaluate`]: the raw value and the exact decimal of a
/// number.
pub(crate) struct Outcome {
    pub(crate) raw: Raw,
    dec: Option<eval::Exact>,
}

/// Evaluates an expression object without lists for the current values of
/// its parents.
pub(crate) fn evaluate(c: &Construction, d: ExprDef) -> Outcome {
    let e = entry(c, d);
    if e.function {
        // a function that is the undefined constant alone is undefined
        // (`f(x) = ?`), any other one with undefined values is defined
        let raw = Raw::Num(if tree_defined(c, e) { 0.0 } else { f64::NAN });
        Outcome { raw, dec: None }
    } else {
        let (raw, dec) = eval::root(c, e, None);
        Outcome { raw, dec }
    }
}

/// Evaluates an expression object with lists, which builds them in the
/// scratch `lists`; the elements of a list result go to `out`.
fn evaluate_lists(
    c: &Construction,
    id: Option<Id>,
    d: ExprDef,
    lists: &eval::Lists,
    out: &mut Vec<Slot>,
) -> Outcome {
    let e = entry(c, d);
    let raw = if let Ty::List(_) = e.root_ty() {
        let rounding = id.and_then(|id| {
            let style = c.appearance(id);
            if style.default_rounding {
                return None;
            }
            Some(crate::kernel::text::TextRounding {
                rounding: style.input_rounding?,
                own: true,
            })
        });
        let result = eval::root_list_with_rounding(c, e, lists, out, rounding);
        match result.filter(|&len| {
            let Some(style) = id.and_then(|id| c.appearance(id).list_angle_override()) else {
                return true;
            };
            if !lists.charge(out.len() as u64) {
                return false;
            }
            list::apply_angle_style(out, len, style);
            true
        }) {
            Some(len) => Raw::List(len),
            None => {
                out.clear();
                Raw::Num(f64::NAN)
            }
        }
    } else if e.copies_element() {
        eval::root_element(c, e, lists, out)
    } else {
        let (raw, dec) = eval::root(c, e, Some(lists));
        return Outcome { raw, dec };
    };
    Outcome { raw, dec: None }
}

/// The first evaluation can reject an invalid list transform argument.
pub(crate) fn initialize(c: &mut Construction, id: Id, d: ExprDef) -> Result<Value, Error> {
    entry(c, d).distributions.begin();
    entry(c, d).draws.begin();
    distributions::refresh_helpers(c, entry(c, d));
    let result = initialize_tree(c, id, d);
    if let Some(state) = &mut c.exprs.entries[d.index as usize].frequency_template {
        *state = FrequencyTemplate::FirstResult;
    }
    commit_distributions(c, id, d);
    entry(c, d).draws.commit();
    result
}

fn initialize_tree(c: &mut Construction, id: Id, d: ExprDef) -> Result<Value, Error> {
    let e = entry(c, d);
    if e.lists
        && e.nodes.iter().any(|node| matches!(node, Node::If(..)))
        && e.nodes
            .iter()
            .any(|node| matches!(node, Node::Dilate(..) | Node::Transform(..)))
    {
        let meter = eval::Lists::new(Vec::new());
        return eval::with_command_budget(Some(&meter), || {
            let transforms = eval::validate_dilations(c, entry(c, d), &meter)?;
            c.exprs.entries[d.index as usize].nested_transforms = transforms;
            initialize_value(c, id, d)
        });
    }
    initialize_value(c, id, d)
}

fn initialize_value(c: &mut Construction, id: Id, d: ExprDef) -> Result<Value, Error> {
    let (value, invalid_transform_list) = if entry(c, d).lists
        && !matches!(d.kind, Kind::Text | Kind::Function | Kind::FunctionNVar)
    {
        let ((value, _), invalid) = update_lists(c, id, d);
        (value, invalid)
    } else {
        let (value, _) = update_value(c, id, d);
        let invalid = matches!(&entry(c, d).extra, StoredExtra::Text(result)
            if result.invalid_transform_list);
        (value, invalid)
    };
    if invalid_transform_list {
        return Err(Error::InvalidTransformList);
    }
    Ok(value)
}

/// The stored result is needed for rollback after the work deadline has
/// passed, when evaluating the expression again would have no allowance.
pub(crate) struct SavedResult {
    frequency_template: Option<FrequencyTemplate>,
    raw: Raw,
    extra: StoredExtra,
    graph_rewrites: cas::graph::Rewrites,
    expanded_body: Option<std::sync::Arc<Entry>>,
    interval: Option<FunctionInterval>,
    guard: GraphGuard,
    items: Vec<Slot>,
    list_canvas_drawable: bool,
    list_value_revision: u64,
    calls: Option<std::sync::Arc<FunctionCalls>>,
    list_type: Option<Kind>,
    coordinate_layout: Option<list::CoordinateLayout>,
    stuck: Vec<u32>,
    distributions: distributions::Records,
    draws: Option<Box<draws::Records>>,
    list_records: Option<ListRecords>,
    root_transform: Option<TransformActive>,
    nested_transforms: NestedTransforms,
}

impl SavedResult {
    pub(crate) fn of(c: &Construction, d: ExprDef) -> Option<Self> {
        let e = entry(c, d);
        let extra_work = match &e.extra {
            StoredExtra::Text(text) => text.text.as_ref().map_or(0, String::len),
            StoredExtra::Polynomial(coefficients) => coefficients.len(),
            _ => 0,
        };
        let stuck = e.stuck.nodes();
        let list_records = e.lists.then(|| e.list_history.records());
        let record_work = list_records.as_ref().map_or(0, |records| {
            records.shapes.len()
                + records.invalid_transposes.len()
                + records.x_moment_kinds.len()
                + records.matrix_products.len()
        });
        // Pay for saving, and for dropping or restoring the saved slots.
        let transform_work = e
            .nested_transforms
            .values()
            .map(|output| 1 + output.items.len())
            .sum::<usize>();
        let work = 2
            * (1 + e.items.len() + extra_work + stuck.len() + transform_work + record_work) as u64;
        reserve_work(work).then(|| Self {
            frequency_template: e.frequency_template,
            raw: e.raw,
            extra: e.extra.clone(),
            graph_rewrites: e.graph_rewrites.clone(),
            expanded_body: e.expanded_body.clone(),
            interval: e.interval,
            guard: e.guard,
            items: e.items.clone(),
            list_canvas_drawable: e.list_canvas_drawable,
            list_value_revision: e.list_value_revision,
            calls: e.calls.clone(),
            list_type: e.list_type,
            coordinate_layout: e.coordinate_layout,
            stuck: stuck.clone(),
            distributions: e.distributions.snapshot(),
            draws: e.draws.snapshot(),
            list_records: list_records.as_deref().cloned(),
            root_transform: e.root_transform.clone(),
            nested_transforms: e.nested_transforms.clone(),
        })
    }

    pub(crate) fn restore(self, c: &mut Construction, id: Id, d: ExprDef) {
        let e = &mut c.exprs.entries[d.index as usize];
        e.frequency_template = self.frequency_template;
        e.raw = self.raw;
        e.extra = self.extra;
        e.graph_rewrites = self.graph_rewrites;
        e.expanded_body = self.expanded_body;
        e.interval = self.interval;
        e.guard = self.guard;
        e.items = self.items;
        e.list_canvas_drawable = self.list_canvas_drawable;
        e.list_value_revision = self.list_value_revision;
        e.calls = self.calls;
        e.list_type = self.list_type;
        e.root_transform = self.root_transform;
        e.nested_transforms = self.nested_transforms;
        e.coordinate_layout = self.coordinate_layout;
        *e.stuck.nodes() = self.stuck;
        e.distributions.restore(self.distributions);
        e.draws.restore(self.draws);
        if let Some(records) = self.list_records {
            *e.list_history.records() = records;
        }
        refresh_armed(c, id);
    }
}

/// Recomputes the expression object `d` and keeps its result; its value,
/// and whether it changed (see [`store`]).
pub(crate) fn update(c: &mut Construction, id: Id, d: ExprDef) -> (Value, bool) {
    if d.kind == Kind::Function {
        let e = &mut c.exprs.entries[d.index as usize];
        if e.guard == GraphGuard::Simple {
            e.guard = GraphGuard::Wrapped;
        }
    }
    if d.kind == Kind::Function && c.exprs.pending != Some(d.index) && entry(c, d).calls.is_some() {
        c.exprs.edited_body_calls = true;
    }
    let e = entry(c, d);
    e.distributions.begin();
    e.draws.begin();
    if e.graph_rewrites.is_some() {
        c.exprs.entries[d.index as usize].graph_rewrites = cas::graph::refresh(c, e);
    }
    distributions::refresh_helpers(c, entry(c, d));
    let (value, changed) = update_value(c, id, d);
    if let Some(state) = &mut c.exprs.entries[d.index as usize].frequency_template {
        *state = FrequencyTemplate::Updated;
    }
    commit_distributions(c, id, d);
    let e = entry(c, d);
    e.draws.commit();
    // A parameterized point can pass through the same coordinates on
    // distinct branches. Tangent and curvature read its parameter.
    let curve_point = d.kind == Kind::Point
        && matches!(e.nodes[e.root as usize], Node::Apply(source, _) if c.kind(source) == Kind::Curve);
    (value, changed || curve_point)
}

/// Keeps the distribution steps of one compute of `d`, the expression of
/// `id`.
fn commit_distributions(c: &mut Construction, id: Id, d: ExprDef) {
    let (history, armed) = entry(c, d).distributions.commit();
    c.exprs.distribution_history |= history;
    note_armed(c, id, armed);
}

/// Records whether the expression of `id` holds an armed distribution
/// command (see [`distributions`]), so that an update looks for armed
/// commands there only.
pub(crate) fn note_armed(c: &mut Construction, id: Id, armed: bool) {
    let list = &mut c.exprs.armed;
    match list.binary_search(&id.0) {
        Ok(at) if !armed => {
            list.remove(at);
        }
        Err(at) if armed => list.insert(at, id.0),
        _ => {}
    }
    c.exprs.armed_distributions |= armed;
    c.exprs.armed_distributions &= !list.is_empty();
}

/// [`note_armed`] for the expression `id` has now.
pub(crate) fn refresh_armed(c: &mut Construction, id: Id) {
    let armed = matches!(c.def(id), Def::Expr(d) if armed_distribution(c, d));
    note_armed(c, id, armed);
}

/// Takes the objects that may hold an armed distribution command; see
/// [`note_armed`].
pub(crate) fn take_armed(c: &mut Construction) -> Vec<usize> {
    std::mem::take(&mut c.exprs.armed)
}

/// Gives back those of the objects of [`take_armed`] that are armed.
pub(crate) fn give_armed(c: &mut Construction, armed: Vec<usize>) {
    c.exprs.armed_distributions &= !armed.is_empty();
    c.exprs.armed = armed;
}

/// Whether an update since the last call stepped a distribution state that
/// depends on its history; clears the flag.
pub(crate) fn take_distribution_history(c: &mut Construction) -> bool {
    std::mem::take(&mut c.exprs.distribution_history)
}

/// Whether a distribution command may be armed; `false` is certain.
pub(crate) fn may_have_armed_distributions(c: &Construction) -> bool {
    c.exprs.armed_distributions
}

/// Records that no distribution command is armed.
pub(crate) fn clear_armed_distributions(c: &mut Construction) {
    c.exprs.armed_distributions = false;
}

/// Whether a distribution command of `d` is armed: its last build failed
/// while an older distribution stayed.
pub(crate) fn armed_distribution(c: &Construction, d: ExprDef) -> bool {
    entry(c, d).distributions.armed()
}

/// Whether a distribution command of `d` built no distribution at all.
pub(crate) fn failed_distribution(c: &Construction, d: ExprDef) -> bool {
    entry(c, d).distributions.failed()
}

/// Names the objects the update in progress reaches, by index and in
/// order, or `None` once it is done. `own` is the expression of an object
/// redefined with the definition it has, whose own algorithm computes
/// again.
pub(crate) fn set_distribution_cascade(
    c: &mut Construction,
    reached: Option<Vec<usize>>,
    own: Option<ExprDef>,
) {
    c.exprs.cascade.set(reached, own.map(|d| d.index));
}

/// `Construction.replace` keeps the algorithm of an object that is
/// redefined with the definition it has: the commands of the new tree keep
/// the distributions of the old one's, node by node.
pub(crate) fn keep_distributions(c: &Construction, old: Def, new: Def) {
    let (Def::Expr(old), Def::Expr(new)) = (old, new) else {
        return;
    };
    if old.index != new.index {
        let records = entry(c, old).distributions.snapshot();
        entry(c, new).distributions.restore(records);
    }
}

/// Whether the tree of `d` has a random command.
pub(crate) fn has_random(c: &Construction, d: ExprDef) -> bool {
    entry(c, d)
        .nodes
        .iter()
        .any(|node| matches!(node, Node::Random(..) | Node::RandomList(..)))
}

pub(crate) fn random_stamp(c: &Construction, d: ExprDef) -> Option<u64> {
    entry(c, d).draws.stamp()
}

pub(crate) fn restart_random_draws(c: &Construction, def: ExprDef) -> bool {
    entry(c, def).draws.restart()
}

/// The random command at the root of `d`, as `SetRandomValue` finds it,
/// and whether it is the expression of a `Sequence` at the root
/// (`AlgoSequence.setRandomValue`).
fn random_root(c: &Construction, d: ExprDef) -> Option<(u32, bool)> {
    let e = entry(c, d);
    let is_random = |i: u32| matches!(e.nodes[i as usize], Node::Random(..));
    match e.nodes[e.root as usize] {
        Node::Random(..) | Node::RandomList(..) => Some((e.root, false)),
        Node::Seq(body, ..) if is_random(body) => Some((body, true)),
        // `RandomElement`: the position it drew
        Node::ListOp(ListOp::Element(_) | ListOp::ObjectIndex(_), _, index) if is_random(index) => {
            Some((index, false))
        }
        _ => None,
    }
}

/// The position in its list of the element `value` of the `RandomElement`
/// at the root of `d`: `None` for any other object, `Some(None)` when no
/// element is equal.
pub(crate) fn random_element_position(
    c: &Construction,
    d: ExprDef,
    value: &Value,
) -> Option<Option<f64>> {
    commands::random::element_position(c, entry(c, d), value)
}

/// The numbers the random command at the root of `d` drew.
pub(crate) fn random_root_values(c: &Construction, d: ExprDef) -> Option<Vec<f64>> {
    let (node, elements) = random_root(c, d)?;
    Some(entry(c, d).draws.root_values(node, elements))
}

/// Gives the random command at the root of `d` the numbers `values` for
/// its next update (`SetRandomValue`); `load` draws a number it refuses
/// again, else it keeps the old one.
pub(crate) fn give_random_root_values(
    c: &Construction,
    d: ExprDef,
    values: &[f64],
    load: bool,
) -> bool {
    let Some((node, elements)) = random_root(c, d) else {
        return false;
    };
    // `SetValue` of a `Shuffle` gives its elements, which pick the numbers
    // that draw them; the elements left are drawn again
    if !load {
        if let Some(draws) = commands::random::shuffle_draws(c, entry(c, d), values) {
            // lists of different lengths change nothing
            let Some(draws) = draws else {
                return false;
            };
            entry(c, d)
                .draws
                .give_root(node, elements, &draws, draws::Refused::Draw);
            return true;
        }
    }
    let refused = if load {
        draws::Refused::Draw
    } else {
        draws::Refused::Keep
    };
    entry(c, d).draws.give_root(node, elements, values, refused);
    true
}

/// Forgets the distribution states of `d` that a new algorithm would not
/// have; tells whether `d` must be computed again.
pub(crate) fn reset_distributions(c: &Construction, d: ExprDef) -> bool {
    entry(c, d).distributions.reset()
}

fn refresh_expanded_body(c: &mut Construction, d: ExprDef) {
    let expanded = commands::text::expanded_body(c, entry(c, d));
    c.exprs.entries[d.index as usize].expanded_body = expanded.map(std::sync::Arc::new);
}

fn update_value(c: &mut Construction, id: Id, d: ExprDef) -> (Value, bool) {
    if d.kind == Kind::Function && entry(c, d).expands_body {
        refresh_expanded_body(c, d);
    }
    let e = entry(c, d);
    if matches!(e.nodes[e.root as usize], Node::FunctionAsymptotes(a) if matches!(e.nodes[a as usize], Node::Obj(_)))
        && c.exists(id)
        && c.value(id) == Value::Undefined
    {
        // The implicit asymptote algorithm leaves its list undefined once
        // its input becomes undefined, even if it later computes new lines.
        return (Value::Undefined, false);
    }
    if let (Kind::Function | Kind::FunctionNVar, Some((_, op, a, b))) = (d.kind, e.cas_root()) {
        let result = cas::function(c, e, op, a, b);
        let e = &mut c.exprs.entries[d.index as usize];
        e.raw = Raw::Num(if result.is_some() { 0.0 } else { f64::NAN });
        e.extra = result.map_or(StoredExtra::None, |form| {
            StoredExtra::Cas(std::sync::Arc::new(form))
        });
        let value = if d.kind == Kind::FunctionNVar && matches!(e.extra, StoredExtra::Cas(_)) {
            Value::FunctionNVar
        } else {
            value(d, e.raw)
        };
        return (value, true);
    }

    if d.kind == Kind::FunctionNVar && !e.copies_element() {
        return (current(c, d), true);
    }
    if d.kind == Kind::Text {
        // The text being initialized has no definition in the construction
        // yet. AlgoLaTeX inherits the source's symbolic mode only at creation.
        let inherit = !c.exists(id) && symbolic::formula_inherits_mode(c, e);
        let (result, transforms, empty_simplify) = eval::text_root(
            c,
            e,
            c.text_latex_override(id),
            inherit || c.symbolic.contains_key(&id),
            c.text_number_rounding(id),
        );
        if inherit && !result.invalid_transform_list {
            c.symbolic.insert(id, None);
        }
        let e = &mut c.exprs.entries[d.index as usize];
        e.nested_transforms.extend(transforms);
        if empty_simplify && e.text().is_some() {
            return (Value::Text, false);
        }
        let old = match &e.extra {
            StoredExtra::Text(old) => Some(old.as_ref()),
            _ => None,
        };
        let changed = Some(&result) != old;
        if changed {
            e.extra = StoredExtra::Text(Box::new(result));
        }
        return (
            if e.text().is_some() {
                Value::Text
            } else {
                Value::Undefined
            },
            changed,
        );
    }
    if entry(c, d).lists {
        return update_lists(c, id, d).0;
    }
    if let Some(interval) = entry(c, d).evaluate_interval(c) {
        c.exprs.entries[d.index as usize].interval = Some(interval);
    }
    let e = entry(c, d);
    if let Node::PolynomialPart(remainder, a, b) = e.nodes[e.root as usize] {
        let coefficients = commands::polynomial::divide(c, e, remainder, a, b);
        let e = &mut c.exprs.entries[d.index as usize];
        e.raw = Raw::Num(if coefficients.is_some() {
            0.0
        } else {
            f64::NAN
        });
        e.extra = coefficients.map_or(StoredExtra::None, StoredExtra::Polynomial);
        return (value(d, e.raw), true);
    }
    let out = evaluate(c, d);
    (value(d, out.raw), store(c, d, out))
}

/// [`update`] of a tree with lists. The scratch buffers are taken from the
/// table and given back, so a recompute allocates nothing once they have
/// grown.
#[inline(never)]
fn update_lists(c: &mut Construction, id: Id, d: ExprDef) -> ((Value, bool), bool) {
    let lists = eval::Lists::new(std::mem::take(&mut c.exprs.arena));
    let mut items = std::mem::take(&mut c.exprs.out);
    items.clear();
    let mut out = evaluate_lists(c, Some(id), d, &lists, &mut items);
    let previous = entry(c, d);
    if c.exprs.waiting_list == Some(d.index) {
        let kept = match (
            previous.nodes[previous.root as usize],
            out.raw,
            previous.raw,
        ) {
            (Node::List(first, len), Raw::List(new), Raw::List(old)) => keep_computed_items(
                previous,
                (first, len),
                &mut items,
                (0, new),
                &previous.items,
                (0, old),
            ),
            _ => false,
        };
        if !kept {
            items.clear();
            items.extend_from_slice(&previous.items);
            out.raw = previous.raw;
        }
    }
    if previous.indexes_conic() {
        let old = previous.items.first();
        if c.children(id).next().is_none() {
            if items.is_empty() {
                items.push(Slot::undefined(Kind::ImplicitCurve));
            }
        } else if items.is_empty() || old.is_some_and(|slot| slot.kind == Kind::ImplicitCurve) {
            items.clear();
            items.extend(old.cloned());
            out.raw = Raw::Num(f64::NAN);
        }
    }
    let invalid_transform_list = lists.invalid_transform_list.get();
    let transforms = lists.take_nested_transforms();
    let root_transform = lists.root_transform.take();
    let calls = lists.calls.take();
    c.exprs.has_full_calls |= calls.is_some();
    c.exprs.arena = lists.into_arena();
    let e = &mut c.exprs.entries[d.index as usize];
    e.calls = calls.map(|mut calls| {
        calls.revision = new_list_value_revision();
        std::sync::Arc::from(calls)
    });
    e.root_transform = root_transform;
    e.nested_transforms.extend(transforms);
    // AlgoFirst and AlgoLast flag an invalid result without clearing
    // their previous function copies. AlgoFoldFunctions reads those
    // copies by size even while the list itself is undefined.
    let retained =
        !matches!(out.raw, Raw::List(_)) && items.is_empty() && e.retains_function_items();
    let items_changed = !retained && !list::same_slots(&e.items, &items);
    if items_changed {
        if e.retains_function_items() {
            // A later invalid count must see this particular copy, even
            // if the two count changes would otherwise coalesce on redo.
            let mut records = e.list_history.records();
            records.revision = records.revision.wrapping_add(1);
        }
        // The compact list is already bounded by the list evaluator.
        e.list_canvas_drawable = list::canvas_drawable_slots(&items);
        e.list_value_revision = new_list_value_revision();
        // GeoList.add remembers the class of the first element. Clearing
        // the list retains that class for AlgoListElement and for XML.
        if matches!(out.raw, Raw::List(1..)) {
            e.list_type = items.first().map(|slot| slot.kind);
        }
        e.items.clear();
        e.items.extend_from_slice(&items);
    }
    if items_changed || !e.raw.same(out.raw) {
        e.coordinate_layout = match out.raw {
            Raw::List(len) => list::CoordinateLayout::of(List::new(&items, len)),
            _ => None,
        };
    }
    let v = copy_value(d, out.raw, entry(c, d).copies_element(), &items);
    c.exprs.out = items;
    let changed = store(c, d, out);
    // Selectors and dependent list aliases forward their input update even
    // when the elements stay equal. Transforms can act on retained outputs.
    // A copied element keeps its data outside its value: it always forwards.
    let e = entry(c, d);
    // A retained function can still read live parameters. The list
    // remains undefined, but its fold and all readers must run again.
    let list_updated = d.kind == Kind::List
        && (e.has_if_algorithm
            || matches!(e.nodes[e.root as usize], Node::Obj(_))
            || (retained && !e.items.is_empty()));
    (
        (
            v,
            changed || items_changed || list_updated || e.copies_element(),
        ),
        invalid_transform_list,
    )
}

/// `AlgoDependentFunction.inputDefined`: a function is defined when every
/// object it names is, and every command in it has a result. A number with
/// an infinite raw value counts as defined, as in GeoGebra.
fn inputs_defined(c: &Construction, e: &Entry) -> bool {
    if e.interval.is_some_and(|interval| !interval.defined) {
        return false;
    }
    // only `AlgoDependentFunction` asks for a graph, not a function of several
    // variables or a coordinate of a curve
    let reads_arcs = !matches!(e.nodes[e.root as usize], Node::SystemFunction(..))
        && (e.curve_parameter.is_none() || e.interval.is_some())
        && e.inputs.iter().any(|&id| is_arc(c, id));
    if e.checks_branches || reads_arcs {
        let meter = eval::Lists::new(Vec::new());
        let ctx = eval::Ctx::<true> {
            meter: Some(&meter),
            ..eval::Ctx::new(c, e, &eval::Env::None)
        };
        if reads_arcs && reads_arc(&ctx, e.root) || meter.over() {
            return false;
        }
        if e.checks_branches {
            return defined_below(&ctx, e.root) && !meter.over();
        }
    }
    e.inputs.iter().all(|&id| function_input_defined(c, id))
        && e.nodes.iter().all(|n| match *n {
            Node::Cmd(def, hint) => command_defined(c, def, hint),
            Node::Apply(id, _) => !evaluatable::is_no_graph(c, id),
            _ => true,
        })
}

pub(crate) fn object_defined(c: &Construction, id: Id) -> bool {
    match (c.kind(id), c.def(id)) {
        (Kind::Number | Kind::Angle, Def::Expr(d)) => {
            !matches!(raw(c, d), Raw::Num(v) if v.is_nan())
        }
        (Kind::Circle, _) => c.value(id).is_defined() || c.has_infinite_circle_center(id),
        _ => c.value(id).is_defined(),
    }
}

/// `AlgoDependentFunction.isInputElemInvalid`: whether an arc or a sector
/// is an input of the subtree at `i`, where it counts as the function of its
/// graph, which it does not have. A command is an object of its own, and the
/// objects inside an `If` operation do not count.
fn reads_arc(ctx: &eval::Ctx<'_, true>, i: u32) -> bool {
    if ctx.stop(1) {
        return false;
    }
    match ctx.node(i) {
        Node::Obj(id) | Node::ItemObject(id) => is_arc(ctx.c, id),
        Node::If(IfMode::Algo | IfMode::AlgoNext, ..) => ctx
            .if_alternative(i)
            .is_some_and(|branch| reads_arc(ctx, branch)),
        Node::Un(Un::Length, _) => false,
        Node::Bin(op, ..) if op.is_command() => false,
        node @ (Node::Un(..)
        | Node::Bin(..)
        | Node::Tuple(..)
        | Node::Polar(..)
        | Node::Vector(_)
        | Node::List(..)
        | Node::Item(_)
        | Node::Apply(..)) => children(&node).any(|child| reads_arc(ctx, child)),
        _ => false,
    }
}

fn is_arc(c: &Construction, id: Id) -> bool {
    matches!(c.kind(id), Kind::Arc | Kind::Sector)
}

fn function_input_defined(c: &Construction, id: Id) -> bool {
    // A projective point is defined in GeoGebra. Its Cartesian coordinates
    // still evaluate to NaN, and commands that require them stay undefined.
    object_defined(c, id)
        || c.point_at_infinity(id)
            .is_some_and(|(x, y, _)| x != 0.0 || y != 0.0)
}

fn command_defined(c: &Construction, def: Def, hint: crate::algo::intersect::Hint) -> bool {
    match c.command_value(def, hint) {
        Some(Value::Number(v)) => !v.is_nan(),
        other => other.is_some(),
    }
}

/// `inputDefined` of a function with an `If`: the objects inside an `If`
/// operation do not count (`ExpressionNode.getUnconditionalVars`); an
/// `AlgoIf` (an `If` whose conditions do not read `x`) is a helper
/// function, defined when a condition is true and the branch it picks is.
fn defined_below(ctx: &eval::Ctx<'_, true>, i: u32) -> bool {
    if ctx.stop(1) {
        return false;
    }
    match ctx.node(i) {
        Node::Obj(id) => function_input_defined(ctx.c, id),
        Node::Apply(f, a) => object_defined(ctx.c, f) && defined_below(ctx, a),
        Node::Cmd(def, hint) => {
            eval::with_command_budget(ctx.meter, || command_defined(ctx.c, def, hint))
        }
        // A normal function stays defined even when its parameters make
        // the samples undefined. A scalar distribution is a numeric helper.
        Node::Probability(op, _) if op.is_function() => true,
        Node::Probability(..) => !ctx.full_number(i).is_nan(),
        // The predicate returns a boolean even when its operand is undefined.
        Node::Defined(..) | Node::ObjectDefined(_) => true,
        Node::IntervalBound(..) => !ctx.full_number(i).is_nan(),
        Node::ListOp(ListOp::Sum | ListOp::Product, list, count)
            if ctx.e.tys[list as usize] == Ty::List(Elem::Function) =>
        {
            ctx.function_fold_terms(list, count)
                .is_some_and(|terms| terms.iter().all(|term| term.value.is_defined()))
        }
        // CmdLength supplies a numeric helper for a point or vector.
        Node::Un(Un::Length, a) => defined_below(ctx, a) && !ctx.full_number(i).is_nan(),
        Node::Inverse(a) => defined_below(ctx, a) && inverse::sample(ctx, a, 1.0).is_some(),
        Node::Cas(op, a, b) if op.is_function() => cas::function_is_defined(ctx, i, op, a, b),
        Node::PolynomialPart(remainder, a, b) => {
            commands::polynomial::divide(ctx.c, ctx.e, remainder, a, b).is_some()
        }
        Node::Dilate(source, factor, _) => {
            defined_below(ctx, source)
                && !crate::algo::transform::zero_dilation(ctx.full_number(factor))
        }
        Node::If(IfMode::Algo | IfMode::AlgoNext, ..) => ctx
            .if_alternative(i)
            .is_some_and(|branch| defined_below(ctx, branch)),
        Node::If(..) => true,
        node => children(&node).all(|child| defined_below(ctx, child)),
    }
}

/// The value of an expression object for the current values of its
/// parents, without storing it.
#[inline(never)]
pub(crate) fn current(c: &Construction, d: ExprDef) -> Value {
    let e = entry(c, d);
    if d.kind == Kind::FunctionNVar && !e.copies_element() {
        let defined = if let Some((_, op, a, b)) = e.cas_root() {
            cas::function(c, e, op, a, b).is_some()
        } else {
            match e.nodes[e.root as usize] {
                Node::Side(eq, _) => c.value(eq).is_defined(),
                Node::SystemFunction(_, root) => {
                    inputs_defined(c, e)
                        && !matches!(e.nodes[root as usize], Node::Num(v) if v.is_nan())
                }
                _ => false,
            }
        };
        return if defined {
            Value::FunctionNVar
        } else {
            Value::Undefined
        };
    }
    if d.kind == Kind::Text {
        let (result, _, empty_simplify) = eval::text_root(c, e, None, false, None);
        return if result.text.is_some() || (empty_simplify && e.text().is_some()) {
            Value::Text
        } else {
            Value::Undefined
        };
    }
    if e.lists {
        let mut items = Vec::new();
        let raw = evaluate_lists(c, None, d, &eval::Lists::new(Vec::new()), &mut items).raw;
        copy_value(d, raw, e.copies_element(), &items)
    } else {
        value(d, evaluate(c, d).raw)
    }
}

fn kept_list_shape(c: &Construction, id: Id) -> Option<std::sync::Arc<[list::ListShape]>> {
    let Def::Expr(d) = c.def(id) else {
        return None;
    };
    let e = entry(c, d);
    e.kept_list_shape(e.root)
}

/// The list element an object copies (`AlgoListElement`): the slot of its
/// last evaluation, when the object is defined.
pub(crate) fn element_slot(c: &Construction, id: Id) -> Option<&Slot> {
    defined_slot(c, id).filter(|_| c.value(id).is_defined())
}

/// The list element an object copied last, also while the object is
/// undefined: `AlgoListElement` flags its element without clearing it.
pub(crate) fn stale_element_slot(c: &Construction, id: Id) -> Option<&Slot> {
    defined_slot(c, id)
}

/// The named object a defined copy of a list element shows unchanged; no
/// copy itself, as a copy of a copy takes over its slot.
pub(crate) fn copied_object(c: &Construction, id: Id) -> Option<Id> {
    element_slot(c, id)?.object_id()
}

/// The initial evaluation of a dependent function happens before
/// Desktop expands the full calls. The formal starts at zero. Later
/// samples and edits evaluate the expanded tree without writing the
/// called function's arguments again.
fn initial_body_calls(c: &Construction, entry: &Entry) -> Option<Box<FunctionCalls>> {
    let meter = eval::Lists::new(Vec::new());
    let ctx = eval::Ctx::<true> {
        meter: Some(&meter),
        records_full_calls: true,
        ..eval::Ctx::new(c, entry, &eval::Env::Value(0.0))
    };
    ctx.full(entry.root);
    if meter.over() {
        return None;
    }
    Some(meter.calls.take().unwrap_or_default())
}

fn call_order(c: &Construction, calls: &FunctionCalls, rank: usize) -> (u64, usize) {
    (calls.revision.saturating_sub(c.exprs.calls_at_read), rank)
}

/// On a file read, constructing function bodies sets initial arguments
/// before the subsequent update of the numeric readers.
fn call_read_rank(c: &Construction, id: Id) -> usize {
    let offset = if c.kind(id) == Kind::Function {
        0
    } else {
        c.len()
    };
    offset + c.evaluation_rank(id)
}

/// A snapshot can change which call last supplied the extra coordinates.
/// Skip the scan in constructions with no calls of three or more arguments.
pub(crate) fn calls_out_of_order(c: &Construction) -> bool {
    if c.exprs.deleted_calls.is_some() || c.exprs.edited_body_calls {
        return true;
    }
    if !c.exprs.has_full_calls {
        return false;
    }
    let mut previous = std::collections::BTreeMap::new();
    for functions in [true, false] {
        for position in 0..c.len() {
            let id = Id(c.evaluation_id(position));
            if (c.kind(id) == Kind::Function) != functions {
                continue;
            }
            let Def::Expr(d) = c.def(id) else { continue };
            let Some(calls) = entry(c, d).calls.as_ref() else {
                continue;
            };
            let rank = position + if functions { 0 } else { c.len() };
            let order = call_order(c, calls, rank);
            for &function in calls.tails.keys() {
                if previous
                    .insert(function, order)
                    .is_some_and(|earlier| earlier > order)
                {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn reset_call_order(c: &mut Construction) -> bool {
    // Undo reads the body at the saved values of its arguments. The
    // value below belongs to this snapshot, not to the previous live call.
    let mut changed = false;
    if std::mem::take(&mut c.exprs.edited_body_calls) {
        for position in 0..c.len() {
            let Def::Expr(d) = c.def(Id(c.evaluation_id(position))) else {
                continue;
            };
            if d.kind != Kind::Function {
                continue;
            }
            let index = d.index as usize;
            let e = &c.exprs.entries[index];
            let Some(old) = e.calls.as_ref() else {
                continue;
            };
            let Some(mut calls) = initial_body_calls(c, e) else {
                continue;
            };
            if calls.tails.len() == old.tails.len()
                && calls.tails.iter().all(|(id, tail)| {
                    old.tails.get(id).is_some_and(|prev| {
                        prev.iter()
                            .map(|n| n.to_bits())
                            .eq(tail.iter().map(|n| n.to_bits()))
                    })
                })
            {
                continue;
            }
            calls.revision = old.revision;
            c.exprs.entries[index].calls = Some(std::sync::Arc::from(calls));
            changed = true;
        }
    }
    if !changed && !calls_out_of_order(c) {
        return false;
    }
    c.exprs.deleted_calls = None;
    c.exprs.calls_at_read = new_list_value_revision();
    true
}

/// The most recent full call made in the current construction.
pub(crate) fn last_function_arguments<'a>(
    c: &'a Construction,
    id: Id,
    work: &IntersectionWork,
) -> Option<&'a [f64]> {
    let deleted = c.exprs.deleted_calls.as_ref();
    let mut last = deleted.and_then(|calls| calls.tails.get(&id).map(AsRef::as_ref));
    let mut latest = deleted
        .filter(|_| last.is_some())
        .map(|calls| call_order(c, calls, 0));
    for child in c.children(id) {
        if !work.charge(1) {
            return None;
        }
        let Def::Expr(d) = c.def(child) else { continue };
        let Some(calls) = entry(c, d).calls.as_ref() else {
            continue;
        };
        let Some(args) = calls.tails.get(&id) else {
            continue;
        };
        let order = call_order(c, calls, call_read_rank(c, child));
        if latest.is_none_or(|old| order > old) {
            latest = Some(order);
            last = Some(args.as_ref());
        }
    }
    last
}

pub(crate) fn keep_function_calls_on_delete(c: &mut Construction, old: &Construction) {
    if !old.exprs.has_full_calls && old.exprs.deleted_calls.is_none() {
        return;
    }
    let work = IntersectionWork::new();
    let mut kept = FunctionCalls::default();
    for id in c.ids().filter(|&id| c.kind(id) == Kind::FunctionNVar) {
        let Some(source) = old.id(c.label(id)) else {
            continue;
        };
        if c.label(id).starts_with('\0') || c.kind(id) != old.kind(source) {
            continue;
        }
        if let Some(args) = last_function_arguments(old, source, &work) {
            if args.len() + 2 == system_arity(c, id)
                && Some(args) != last_function_arguments(c, id, &work)
            {
                kept.tails.insert(id, args.into());
            }
        }
        if work.exhausted() {
            return;
        }
    }
    if !kept.tails.is_empty() {
        kept.revision = new_list_value_revision();
        c.exprs.deleted_calls = Some(Box::new(kept));
    }
}

/// An explicit declaration carries its arity in the system function.
/// Other multivariate objects (e.g. implicit coordinates) take x and y.
pub(crate) fn system_arity(c: &Construction, id: Id) -> usize {
    if let Some(e) = function_object_entry(c, id) {
        if let Node::SystemFunction(n, _) = e.nodes[e.root as usize] {
            return n as usize;
        }
    }
    2
}

/// The expression entry a defined function object reads: its own, that of
/// the function it copies from a list, or the tree a calculus command
/// keeps in its record (`Construction::calculus_record`). `None` for a
/// function without a tree, such as a freehand function or the image of
/// one under the transformations of a list.
pub(crate) fn function_object_entry(c: &Construction, id: Id) -> Option<&Entry> {
    if let Some(entry) = c.assigned_function(id) {
        return Some(entry);
    }
    if let Some(entry) = c.tool_function_entry(id) {
        return Some(entry);
    }
    let id = copied_object(c, id).unwrap_or(id);
    match c.def(id) {
        Def::Expr(d) if entry(c, d).copies_element() => element_slot(c, id)?.function_tree(),
        Def::Expr(d) => {
            let e = entry(c, d);
            Some(e.expanded_body.as_deref().unwrap_or(e))
        }
        Def::Calculus(d) if d.has_record() => c.calculus_record(id)?.tree.as_ref(),
        _ => None,
    }
}

/// Whether drawing this function falls back to sampling its path bounds.
/// The interval plotter accepts at most one occurrence of the variable.
pub fn function_plot_queries_path_bounds(c: &Construction, mut id: Id) -> bool {
    let mut copies = 0;
    let e = loop {
        let Some(e) = function_object_entry(c, id) else {
            return false;
        };
        // AlgoFunctionInterval copies the named function's expression.
        if e.interval.is_some() {
            if let Node::Apply(source, arg) = e.nodes[e.root as usize] {
                if matches!(e.nodes[arg as usize], Node::Var) && copies < parse::MAX_DEPTH {
                    id = source;
                    copies += 1;
                    continue;
                }
            }
        }
        break e;
    };
    if !matches!(e.root_ty(), Ty::Num(_)) {
        return false;
    }
    let mut variables = 0;
    let mut pending = vec![e.root];
    while let Some(i) = pending.pop() {
        let node = &e.nodes[i as usize];
        let supported = match *node {
            Node::Var => {
                variables += 1;
                variables <= 1
            }
            Node::Num(_) | Node::MinusOne | Node::Obj(_) | Node::Degree | Node::AngleLiteral(_) => {
                true
            }
            Node::Bin(Bin::Add | Bin::Sub | Bin::Div | Bin::RootPow | Bin::LogB, ..) => true,
            Node::Bin(Bin::Mul, a, b) => {
                (e.tys[a as usize] == Ty::Vec) == (e.tys[b as usize] == Ty::Vec)
            }
            Node::Bin(Bin::Pow, _, b) => !sample_subtree(c, e, b, f64::NAN).is_nan(),
            Node::Un(
                Un::Abs
                | Un::Acos
                | Un::Asin
                | Un::Atan
                | Un::Cos
                | Un::Cosh
                | Un::Cot
                | Un::Csc
                | Un::Exp
                | Un::Ln
                | Un::Log2
                | Un::Log10
                | Un::Sec
                | Un::Sin
                | Un::Sinh
                | Un::Sqrt
                | Un::Tan
                | Un::Tanh,
                _,
            ) => true,
            _ => false,
        };
        if !supported {
            return true;
        }
        pending.extend(children(node));
    }
    false
}

/// Whether the tree of the function object `id` can change after a
/// dependent was parsed: a function a calculus command made, directly or
/// through a copy of a list element. Such a tree is not bounded by the
/// parser's check of the dependent, so the dependent's evaluation is
/// metered (`Entry::inverts`).
fn function_tree_grows(c: &Construction, id: Id) -> bool {
    if c.assigned_function(id).is_some() {
        return true;
    }
    let grows = |id: Id| match c.def(id) {
        Def::Calculus(d) => d.has_record(),
        Def::ToolOutput {
            kind: Kind::Function | Kind::FunctionNVar,
            ..
        } => true,
        Def::Expr(d) => entry(c, d).copies_element(),
        _ => false,
    };
    if !matches!(c.def(id), Def::Expr(d) if entry(c, d).copies_element()) {
        return grows(id);
    }
    // a copy: whatever function its list can hold
    let mut seen = std::collections::HashSet::new();
    let mut pending = vec![id];
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        if grows(id) {
            return true;
        }
        pending.extend(
            c.read_ids(&c.def(id))
                .into_iter()
                .filter(|&p| matches!(c.kind(p), Kind::Function | Kind::List)),
        );
    }
    false
}

fn defined_slot(c: &Construction, id: Id) -> Option<&Slot> {
    let Def::Expr(d) = c.def(id) else {
        return None;
    };
    let e = entry(c, d);
    e.copies_element().then(|| e.items.first()).flatten()
}

impl Construction {
    /// GeoList.getTypeStringForXML, also retained by a cleared list.
    pub fn list_type(&self, id: Id) -> Option<Kind> {
        if self.kind(id) != Kind::List {
            return None;
        }
        match self.def(id) {
            Def::Expr(d) => {
                let e = entry(self, d);
                // AlgoSequence sets a class from its expression even if
                // the initial bounds don't produce a single element.
                e.list_type.or_else(|| match e.nodes[e.root as usize] {
                    Node::Range(..) => Some(Kind::Number),
                    Node::Seq(item, ..) => Some(match e.tys[item as usize] {
                        Ty::Num(1) => Kind::Angle,
                        Ty::Num(_) => Kind::Number,
                        Ty::Bool => Kind::Boolean,
                        Ty::Text => Kind::Text,
                        Ty::Vec | Ty::Complex => types::vec_kind(self, &e.nodes, &e.tys, item),
                        Ty::Function => Kind::Function,
                        Ty::List(_) => Kind::List,
                        Ty::Object => return None,
                    }),
                    _ => None,
                })
            }
            _ => list_slots(self, id)?.first().map(|slot| slot.kind),
        }
    }

    /// The first actual element takes precedence over a stale saved type.
    pub(crate) fn read_list_type(&mut self, id: Id, kind: Kind) {
        if let Def::Expr(d) = self.def(id) {
            if d.kind == Kind::List && !matches!(self.value(id), Value::List { len: 1.. }) {
                self.exprs.entries[d.index as usize].list_type = Some(kind);
            }
        }
    }
}

/// The elements of the list object `id`, when it is a defined list.
pub(crate) fn list(c: &Construction, id: Id) -> Option<List<'_>> {
    let Value::List { len } = c.value(id) else {
        return None;
    };
    let list = List::new(list_slots(c, id)?, len);
    Some(match c.def(id) {
        Def::Expr(d) => list.with_canvas_drawable(entry(c, d).list_canvas_drawable),
        // List-producing charts store only point and segment slots.
        Def::Chart(_) => list.with_canvas_drawable(true),
        _ => list,
    })
}

pub(crate) fn new_list_value_revision() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static REVISION: AtomicU64 = AtomicU64::new(1);
    REVISION.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn portable_tool_list(c: &Construction, id: Id) -> Option<Vec<Slot>> {
    let slots = list_slots(c, id)?;
    Some(slots.iter().map(|slot| slot.copy_for_tool(c)).collect())
}

pub(crate) fn portable_tool_function(c: &Construction, id: Id) -> Option<Entry> {
    use crate::kernel::text::ValueTemplate;
    if !matches!(c.kind(id), Kind::Function | Kind::FunctionNVar) {
        return None;
    }
    let body = c
        .template_value_string(id, ValueTemplate::Xml)?
        .replace('[', "(")
        .replace(']', ")");
    let variables = c.function_variable(id)?;
    let parameters: Vec<_> = variables.split(',').map(str::trim).collect();
    let parsed = match parameters.as_slice() {
        ["x"] => parse::parse_function(c, &body),
        [name] => parse::parse_parameter(c, &body, name),
        _ => parse::parse_system(c, &body, &parameters),
    }
    .ok()?;
    if !parsed.parents.is_empty()
        || parsed.nodes.iter().any(|node| {
            matches!(
                node,
                Node::Cmd(..) | Node::CellLookup(..) | Node::CellRange(..)
            )
        })
    {
        return None;
    }
    let mut entry = Entry::new(c, parsed, true);
    entry.function_of_y = parameters == ["y"];
    if !matches!(parameters.as_slice(), ["x"] | ["x", "y"]) {
        entry.variable = Some(Variable::Named(variables.into()));
    }
    Some(entry)
}

/// A written list holds references to its geometric items. A locus can
/// move one of them without updating the expressions or the list's readers.
pub(crate) fn refresh_list_members(
    c: &mut Construction,
    id: Id,
    changed: &std::collections::BTreeMap<Id, Value>,
) {
    let Def::Expr(d) = c.def(id) else { return };
    let e = &mut c.exprs.entries[d.index as usize];
    let mut dirty = false;
    for slot in &mut e.items {
        let Some(&value) = slot.object_id().and_then(|id| changed.get(&id)) else {
            continue;
        };
        if !slot.value.identical(&value) {
            slot.value = value;
            dirty = true;
        }
    }
    if dirty {
        e.list_value_revision = new_list_value_revision();
    }
}

pub(crate) fn list_value_revision(c: &Construction, id: Id) -> Option<u64> {
    let Def::Expr(d) = c.def(id) else { return None };
    Some(entry(c, d).list_value_revision)
}

fn function_fold_argument(c: &Construction, node: Node, ty: Ty) -> bool {
    let Node::Obj(id) = node else {
        return false;
    };
    ty == Ty::List(Elem::Function)
        || (matches!(ty, Ty::List(Elem::Any | Elem::Object)) && foldable_functions(c, id))
}

/// An empty First or Last has no slots. CmdSum and CmdProduct
/// consult the type string inherited from the source GeoList.
pub(crate) fn foldable_functions(c: &Construction, id: Id) -> bool {
    if !matches!(c.value(id), Value::Undefined | Value::List { len: 0 }) {
        return function_terms(c, id).is_some();
    }
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let e = entry(c, d);
    let Node::ListOp(ListOp::First | ListOp::Last, source, _) = e.nodes[e.root as usize] else {
        return false;
    };
    match e.nodes[source as usize] {
        Node::Obj(list) => c.list_type(list) == Some(Kind::Function),
        Node::List(first, len) if len > 0 => e.tys[first as usize] == Ty::Function,
        _ => false,
    }
}

/// CmdSum chooses the fold over the whole list, even when the limit
/// selects a numeric prefix. A list of only numbers remains numeric.
fn mixed_function_items(c: &Construction, id: Id) -> bool {
    function_terms(c, id) == Some(true)
}

/// A list of Element calls has no single declared element type.
/// Inspect the copies themselves. Return whether there are scalar
/// terms beside the functions, or None for a non-function fold.
fn function_terms(c: &Construction, id: Id) -> Option<bool> {
    let Value::List { len } = c.value(id) else {
        return None;
    };
    let items = list_slots(c, id)?.get(..len as usize)?;
    if !eval::reserve_work(u64::from(len)) {
        return None;
    }
    let mut function = false;
    let mut number = false;
    for item in items {
        match item.kind {
            Kind::Function => function = true,
            Kind::Number | Kind::Angle => number = true,
            _ => return None,
        }
    }
    function.then_some(number)
}

/// A list fold chooses its result class once, when read.
pub fn is_list_fold(c: &Construction, id: Id) -> bool {
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let e = entry(c, d);
    matches!(c.kind(id), Kind::Function | Kind::Number)
        && matches!(
            e.nodes[e.root as usize],
            Node::ListOp(ListOp::Sum | ListOp::Product, ..)
        )
}

/// Reproduce the explicit multiplications in the file. A numeric
/// coefficient f(2) reads as f * 2. A function used as a coefficient
/// instead reads as f(x). The distinction matters when f changes kind.
pub fn saved_fold_product(
    c: &Construction,
    id: Id,
    body: &str,
    variable: &str,
    changed: impl Fn(&str) -> Option<Kind>,
) -> Option<String> {
    let function = c.kind(id) == Kind::Function;
    let bound = crate::bound::Bound::of_saved_text(body, false);
    let mut result = String::new();
    let mut last = 0;
    for token in lex::tokens(body).ok()? {
        let lex::Tok::Name { text, call } = token.tok else {
            continue;
        };
        if bound.binds(&text, token.start) {
            continue;
        }
        let base = text.trim_end_matches(['\'', '′']);
        if base != text && call && c.id(&text).is_none() && changed(base) == Some(Kind::Number) {
            // A derivative of what is now a number loses its parent.
            let Value::Number(v) = c.value(id) else {
                return None;
            };
            return Some(format!("{} = {v}", c.label(id)));
        }
        let multiply = match changed(&text) {
            Some(Kind::Function) => call,
            Some(Kind::Number) if function && !call => false,
            _ => continue,
        };
        result.push_str(&body[last..token.end]);
        result.push('(');
        result.push_str(variable);
        result.push(')');
        if multiply {
            result.push_str(" * ");
        }
        last = token.end;
        if result.len() > crate::spreadsheet::MAX_INPUT_BYTES {
            return None;
        }
    }
    if last == 0 {
        return None;
    }
    result.push_str(&body[last..]);
    let line = format!("{}({variable}) = {result}", c.label(id));
    (line.len() <= crate::spreadsheet::MAX_INPUT_BYTES).then_some(line)
}

/// Only the selector can change which alternative or element a list
/// contributes. Do not replay changes to the values of the terms.
pub fn list_selectors(c: &Construction, list: Id) -> Vec<Id> {
    let Def::Expr(d) = c.def(list) else {
        return Vec::new();
    };
    let e = entry(c, d);
    let mut selected = vec![false; e.nodes.len()];
    let mut sources = Vec::new();
    for (i, node) in e.nodes.iter().enumerate().rev() {
        match *node {
            Node::If(_, test, ..) => selected[test as usize] = true,
            Node::ListOp(
                ListOp::Element(_) | ListOp::ObjectIndex(_) | ListOp::First | ListOp::Last,
                _,
                index,
            ) if index != NONE => selected[index as usize] = true,
            _ => {}
        }
        if selected[i] {
            if let Node::Obj(id) = *node {
                sources.push(id);
            } else {
                for j in children(node) {
                    selected[j as usize] = true;
                }
            }
        }
    }
    sources
}

/// Use the declared element type even for an empty Sequence.
pub(crate) fn is_function_list(c: &Construction, id: Id) -> bool {
    matches!(c.def(id), Def::Expr(d) if entry(c, d).root_ty() == Ty::List(Elem::Function))
}

pub(crate) fn list_slots(c: &Construction, id: Id) -> Option<&[Slot]> {
    if let Some(slots) = c.tool_list_slots(id) {
        return Some(slots);
    }
    match c.def(id) {
        Def::Expr(d) => Some(&entry(c, d).items),
        Def::Chart(_) => c.chart(id).map(|data| data.slots.as_slice()),
        Def::Prove(_) => c.proof(id).map(|data| data.slots.as_slice()),
        Def::Walk(_) => c.walk(id).map(|data| data.slots.as_slice()),
        _ => None,
    }
}

pub(crate) fn coordinate_rows(c: &Construction, id: Id) -> Option<list::CoordinateRows<'_>> {
    if matches!(
        c.def(id),
        Def::ToolOutput {
            kind: Kind::List,
            ..
        }
    ) {
        let list = list(c, id)?;
        return Some(list::CoordinateRows::new(
            list,
            list::CoordinateLayout::of(list)?,
        ));
    }
    let (Def::Expr(d), Value::List { len }) = (c.def(id), c.value(id)) else {
        return None;
    };
    let e = entry(c, d);
    Some(list::CoordinateRows::new(
        List::new(&e.items, len),
        e.coordinate_layout?,
    ))
}

/// Stores the result of [`evaluate`]; tells whether it changed. A function
/// always counts as changed: its values depend on its inputs even when it
/// stays defined.
/// Keeps a result; whether it changed (a decimal of the same value counts:
/// it changes what reads the number).
pub(crate) fn store(c: &mut Construction, d: ExprDef, out: Outcome) -> bool {
    let e = &mut c.exprs.entries[d.index as usize];
    let extra = StoredExtra::from(out.dec);
    let changed = e.function || !e.raw.same(out.raw) || e.extra != extra;
    e.raw = out.raw;
    e.extra = extra;
    changed
}

/// Runs several evaluations under one work limit on the current thread.
pub fn with_evaluation_budget<T>(units: u64, evaluate: impl FnOnce() -> T) -> T {
    with_work_deadline(work_done().saturating_add(units), evaluate)
}

/// `GeoFunction.value`: the value of the function `f` at `x`, `None` when
/// `f` is not a defined function.
pub(crate) fn function_value(c: &Construction, f: Id, x: f64) -> Option<f64> {
    if let Some(entry) = c.assigned_function(f) {
        return c.value(f).is_defined().then(|| eval::sample(c, entry, x));
    }
    if let Some((local, output)) = c.tool_source(f) {
        return function_value(local, output, x);
    }
    match (c.def(f), c.value(f)) {
        (Def::Expr(d), Value::Function) => {
            let e = entry(c, d);
            if e.copies_element() {
                // `AlgoListElement`: the copy is sampled like its element
                if let Some(source) = copied_object(c, f) {
                    return function_value(c, source, x);
                }
                let slot = element_slot(c, f)?;
                return List::new(std::slice::from_ref(slot), 1).function_sample_at(c, 0, x);
            }
            Some(eval::sample(c, e, x))
        }
        (Def::Calculus(d), Value::Function) => {
            let record = c.calculus_record(f)?;
            d.record_value(c, record, f, x)
        }
        (Def::Chart(_), Value::Function) => c.chart(f).map(|data| data.sample(x)),
        _ => None,
    }
}

/// Whether the function object `f` has no expression tree and answers by
/// sampling: a chart function, a freehand or data function of lists, or a copy of
/// a list element.
pub(crate) fn is_sampled_function(c: &Construction, f: Id) -> bool {
    if c.assigned_function(f).is_some() {
        return false;
    }
    let f = copied_object(c, f).unwrap_or(f);
    if matches!(
        c.def(f),
        Def::Calculus(crate::algo::calculus::CalculusDef::NumericInterval { .. })
    ) {
        return c.calculus_record(f).is_some_and(|r| !r.samples.is_empty());
    }
    matches!(
        c.def(f),
        Def::Chart(_)
            | Def::Calculus(
                crate::algo::calculus::CalculusDef::Freehand { .. }
                    | crate::algo::calculus::CalculusDef::Data { .. }
            )
    ) || matches!(c.def(f), Def::Expr(d) if entry(c, d).copies_element())
}

/// The attributes that must agree before comparing two univariate functions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct FunctionSignature {
    pub(crate) boolean: bool,
    pub(crate) of_y: bool,
}

pub(crate) fn function_signature(c: &Construction, id: Id) -> Option<FunctionSignature> {
    if let Some((local, output)) = c.tool_source(id) {
        return function_signature(local, output);
    }
    // a copy of a list element has the attributes of what it copies
    let id = match element_slot(c, id) {
        Some(slot) => slot
            .object_id()
            .or_else(|| slot.image().map(|image| image.source))
            .unwrap_or(id),
        None => id,
    };
    if c.kind(id) == Kind::Function && matches!(c.def(id), Def::Chart(_)) {
        return Some(FunctionSignature {
            boolean: false,
            of_y: false,
        });
    }
    let Def::Expr(d) = c.def(id) else {
        // a function a calculus command made is always a numeric graph of x
        return matches!(c.def(id), Def::Calculus(d) if d.has_record()).then_some(
            FunctionSignature {
                boolean: false,
                of_y: false,
            },
        );
    };
    let e = entry(c, d);
    e.function.then(|| FunctionSignature {
        boolean: e.root_ty() == Ty::Bool,
        of_y: e.function_of_y,
    })
}

pub(crate) use commands::logical::{conditional_branch, conditional_kind, define_geometry_if};
pub(crate) use commands::relation::{
    compare_objects, define_relation, evaluate_relation, relation_reports,
};

pub(crate) fn is_independent_text(c: &Construction, id: Id) -> bool {
    commands::text::is_independent(c, id)
}

pub(crate) fn has_literal_text_items(c: &Construction, def: ExprDef) -> bool {
    let e = entry(c, def);
    matches!(e.nodes[e.root as usize], Node::List(..)) && e.tys.contains(&Ty::Text)
}

pub(crate) fn initial_frequency_table(c: &Construction, def: ExprDef) -> bool {
    entry(c, def).frequency_template == Some(FrequencyTemplate::FirstResult)
}

pub(crate) fn uses_table_text(c: &Construction, def: ExprDef) -> bool {
    entry(c, def)
        .nodes
        .iter()
        .any(|node| matches!(node, Node::TextCmd(TextOp::Table, ..)))
}

pub(crate) fn text_presentation(
    c: &Construction,
    id: Id,
) -> Option<crate::kernel::text::TextPresentation> {
    if let Some((local, output)) = c.tool_source(id) {
        return text_presentation(local, output);
    }
    let Def::Expr(def) = c.def(id) else {
        return None;
    };
    match &entry(c, def).extra {
        StoredExtra::Text(result) => Some(result.presentation),
        _ => None,
    }
}

pub(crate) fn accepts_text_argument(c: &Construction, source: &str) -> bool {
    parse::parse_argument(c, source).is_ok()
}

pub(crate) use cas::displayed as symbolic_value;
pub(crate) use commands::text::coordinate_value;
pub(crate) use commands::text::superscript;

pub(crate) fn text_value(c: &Construction, id: Id) -> Option<&str> {
    if let Some((local, output)) = c.tool_source(id) {
        return text_value(local, output);
    }
    let Def::Expr(d) = c.def(id) else {
        return None;
    };
    entry(c, d).text()
}

pub(crate) fn replace_text_value(
    c: &mut Construction,
    def: ExprDef,
    text: String,
    latex: bool,
) -> bool {
    let entry = &mut c.exprs.entries[def.index as usize];
    let StoredExtra::Text(result) = &mut entry.extra else {
        return false;
    };
    result.text = Some(text);
    result.presentation.latex = latex;
    true
}

pub(crate) fn relation_number(c: &Construction, id: Id) -> f64 {
    match c.value(id) {
        Value::Number(v) => v,
        _ => match c.def(id) {
            Def::Expr(d) if c.kind(id).is_number() => match raw(c, d) {
                Raw::Num(v) => v,
                _ => f64::NAN,
            },
            _ => f64::NAN,
        },
    }
}

/// The entry of a tree the calculus commands built themselves (see
/// `algo::calculus`), sampled like a function's tree.
pub(crate) fn function_entry(c: &Construction, parsed: parse::Parsed) -> Entry {
    Entry::new(c, parsed, true)
}

pub(crate) fn parse_function_value(
    c: &Construction,
    source: &str,
    variable: &str,
) -> Option<Entry> {
    let parsed = match variable {
        "x" => parse::parse_function(c, source),
        "y" => parse::parse_parameter(c, source, variable),
        _ => parse::parse_variable(c, source, variable),
    }
    .ok()?;
    if !matches!(parsed.tys[parsed.root as usize], Ty::Num(_) | Ty::Bool)
        || matches!(parsed.nodes[parsed.root as usize], Node::Num(value) if value.is_nan())
    {
        return None;
    }
    let mut entry = function_entry(c, parsed);
    entry.grows = true;
    entry.inverts = true;
    if variable != "x" {
        entry.variable = Some(Variable::Named(variable.into()));
    }
    Some(entry)
}

/// Dependent function expressions that expand calls reset the function tree
/// on computation. Ordinary dependent expressions update only definedness.
pub(crate) fn replaces_function_value(c: &Construction, def: Def) -> bool {
    match def {
        Def::Expr(d) if d.kind == Kind::Function => {
            let e = entry(c, d);
            e.copies_element()
                || e.nodes.iter().any(|node| {
                    matches!(node, Node::Apply(..) | Node::Apply2(..) | Node::ApplyN(..))
                })
        }
        _ => true,
    }
}

/// The entry of the expression object `d`, for the calculus commands that
/// read the tree of their source function.
pub(crate) fn source_entry(c: &Construction, d: ExprDef) -> &Entry {
    entry(c, d)
}

/// `GeoFunction.value` of a tree the calculus commands built, without
/// keeping the entry (the antiderivative at a bound of integration).
pub(crate) fn sample_parsed(c: &Construction, parsed: &parse::Parsed, x: f64) -> f64 {
    eval::sample(c, &Entry::new(c, parsed.clone(), true), x)
}

/// `GeoFunction.value` of a tree the calculus commands built; the entry is
/// one of their records.
pub(crate) fn sample_tree(c: &Construction, e: &Entry, x: f64) -> f64 {
    eval::sample(c, e, x)
}

/// `GeoFunction.value` of the subtree `i` of a function's tree: a branch
/// of a conditional function the conditional integral integrates
/// (`AlgoIntegralDefinite.computeConditional`).
pub(crate) fn sample_subtree(c: &Construction, e: &Entry, i: u32, x: f64) -> f64 {
    eval::sample_subtree(c, e, i, x)
}

/// The argument of a point defined as `curve(t)` (`VEC_FUNCTION` with the
/// curve on the left), which `AlgoTangentCurve` reads as the parameter.
pub(crate) fn curve_call_argument(c: &Construction, point: Id, curve: Id) -> Option<f64> {
    let Def::Expr(d) = c.def(point) else {
        return None;
    };
    let e = &c.exprs.entries[d.index as usize];
    match e.nodes[e.root as usize] {
        Node::Apply(f, arg) if f == curve => Some(eval::sample_subtree(c, e, arg, f64::NAN)),
        _ => None,
    }
}

/// The boolean value of the subtree `i` of a function's tree at `x`, and
/// whether it is defined (`Bounds.addRestriction`'s condition checks).
pub(crate) fn subtree_bool(c: &Construction, e: &Entry, i: u32, x: f64) -> Option<(bool, bool)> {
    match eval::subtree(c, e, i, x) {
        eval::Val::B(v, defined) => Some((v, defined)),
        _ => None,
    }
}

/// Whether the subtree `i` of a function's tree is a number (`Ty::Num`),
/// which the constant side of a branch bound's comparison must be
/// (`NumberValue`).
pub(crate) fn subtree_is_number(e: &Entry, i: u32) -> bool {
    matches!(e.tys[i as usize], Ty::Num(_))
}

/// `GeoFunction.isDefined` of a tree the calculus commands built: its
/// objects are defined, and the root is not the constant `NaN` that
/// GeoGebra's no-CAS integrator builds for a rule it cannot integrate
/// (`ExpressionNode.isDefined`).
pub(crate) fn tree_defined(c: &Construction, e: &Entry) -> bool {
    inputs_defined(c, e) && !matches!(e.nodes[e.root as usize], Node::Num(v) if v.is_nan())
}

/// The nodes of an entry, for the calculus commands that walk the tree of
/// their source function.
pub(crate) fn nodes_of(e: &Entry) -> &[Node] {
    &e.nodes
}

/// Whether a command in the expression reads a graphics window.
pub(crate) fn reads_view(c: &Construction, d: ExprDef) -> bool {
    entry(c, d)
        .nodes
        .iter()
        .any(|node| matches!(node, Node::Cmd(def, _) if crate::kernel::views::reads_view(c, def)))
}

/// The root node index of an entry.
pub(crate) fn root_of(e: &Entry) -> u32 {
    e.root
}

/// The number literals of a tree, in tree order
/// (`AlgoCoefficients.extractConstants`: every `MyDouble` leaf is a
/// constant — a degree sign included — collected by the pre-order walk of
/// `ExpressionNode.any`, which covers the tree, not the parser's arena).
fn constant_literals(e: &Entry, root: u32) -> Vec<f64> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        match e.nodes[i as usize] {
            Node::Num(v) => out.push(v),
            Node::MinusOne => out.push(-1.0),
            Node::Degree => out.push(math::PI_180),
            Node::AngleLiteral(v) => out.push(v),
            ref node => {
                let mut kids: Vec<u32> = children(node).filter(|&k| k != NONE).collect();
                kids.reverse();
                stack.extend(kids);
            }
        }
    }
    out
}

/// The parsed tree of an entry again, for the copy an order-zero
/// derivative is.
/// The parameter name a Cartesian curve's coordinate function uses, for
/// the variable forms of the derivative commands.
pub(crate) fn curve_parameter(e: &Entry) -> Option<&str> {
    e.curve_parameter.as_deref()
}

pub(crate) fn parsed_of(e: &Entry) -> parse::Parsed {
    parse::Parsed {
        root: e.root,
        nodes: e.nodes.clone(),
        lits: e.lits.clone(),
        tys: e.tys.clone(),
        parents: e.parents.clone(),
        inputs: e.inputs.clone(),
        depth: e.depth,
        cost: e.cost,
        vars: e.vars,
        uses_var: false,
        uses_y: false,
    }
}

/// Charges `n` units of evaluation work (see [`eval`]), which the loops of
/// the calculus commands stay inside.
pub(crate) fn charge(n: u64) {
    eval::work(n);
}

/// Adds a tree the calculus commands built as the object `name`: a
/// coefficient list, or a hidden list of points. The kinds are those
/// [`add_parsed`] takes; a tree without parents still becomes a
/// dependent object, like a list it builds.
pub(crate) fn add_built(
    c: &mut Construction,
    name: &str,
    parsed: parse::Parsed,
    kind: Kind,
) -> Result<Id, Error> {
    add_parsed(c, name, parsed, kind, AngleStyle::Unbounded, false)
}

/// Whether the expression is `Product(expression, k, from, to)` of a point
/// or vector expression.
pub(crate) fn is_coordinate_product(c: &Construction, d: ExprDef) -> bool {
    let e = entry(c, d);
    matches!(e.nodes[e.root as usize], Node::Call(CallOp::Fold, ..))
        && matches!(e.tys[e.root as usize], Ty::Vec | Ty::Complex)
}

/// Whether an expression with coordinates has the value of a point or a
/// vector in the style `COORD_POLAR` when it is defined: a polar pair, an
/// object printed in that style, or a sum, a difference, a product or a
/// quotient with one (`ExpressionNodeEvaluator` computes those in the
/// operand's own value object, which keeps its style).
pub(crate) fn polar_value(c: &Construction, d: ExprDef) -> bool {
    polar_entry(c, entry(c, d))
}

/// [`polar_value`] of an expression before it is added to the construction.
pub(crate) fn polar_entry(c: &Construction, e: &Entry) -> bool {
    fn is(c: &Construction, e: &Entry, i: u32) -> bool {
        match e.nodes[i as usize] {
            Node::Polar(..) => true,
            Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Div, a, b) => {
                is(c, e, a) || is(c, e, b)
            }
            Node::Obj(id) => c.coordinate_mode(id) == Some(crate::algo::point::CoordMode::Polar),
            _ => false,
        }
    }
    is(c, e, e.root)
}

/// The last stored result.
pub(crate) fn raw(c: &Construction, d: ExprDef) -> Raw {
    entry(c, d).raw
}

/// The value an object shows for a result. An infinite number is a value
/// like any other (`GeoNumeric.isDefined` only refuses NaN). A dependent
/// point with an infinite coordinate is undefined (`AlgoDependentPoint`);
/// an angle or a vector keeps its infinity in [`Raw`] but shows as
/// undefined.
pub(crate) fn value(d: ExprDef, raw: Raw) -> Value {
    match (d.kind, raw) {
        (Kind::Number, Raw::Num(v)) if !v.is_nan() => Value::Number(v),
        (Kind::Angle, Raw::Num(v)) if v.is_finite() => Value::Number(d.angle_style.value(v)),
        // AlgoDependentPoint rejects infinite coordinates. A constant point,
        // created directly by AlgebraProcessor, still owns both coordinates.
        (Kind::Point, Raw::Vec(x, y) | Raw::Complex(x, y))
            if (x.is_finite() && y.is_finite())
                || (d.allows_infinite_point && !(x.is_nan() || y.is_nan())) =>
        {
            Value::Point { x, y }
        }
        (Kind::Point, Raw::Homogeneous([x, y, z])) => Value::homogeneous_point(x, y, z),
        // `AlgoDependentVector` takes the coordinates of a complex result too
        (Kind::Vector, Raw::Vec(x, y) | Raw::Complex(x, y)) if !(x.is_nan() || y.is_nan()) => {
            Value::Vector { x, y }
        }
        (Kind::Function, Raw::Num(v)) if !v.is_nan() => Value::Function,
        // `AlgoDependentBoolean`: a boolean is never undefined, a
        // comparison of an undefined number is false
        (Kind::Boolean, Raw::Num(v)) if !v.is_nan() => Value::Bool(v == 1.0),
        (Kind::List, Raw::List(len)) => Value::List { len },
        // a list element the object copies: what the element shows
        (Kind::Curve, Raw::Curve(start, end)) if start.is_finite() && end.is_finite() => {
            Value::Curve { start, end }
        }
        (Kind::Polygon, Raw::Num(area)) if area.is_finite() => Value::Polygon { area },
        (Kind::PolyLine, Raw::Num(length)) if length.is_finite() => Value::PolyLine { length },
        (Kind::Arc, Raw::Num(length)) if length.is_finite() => Value::Arc { length },
        (Kind::Sector, Raw::Num(area)) if area.is_finite() => Value::Sector { area },
        _ => Value::Undefined,
    }
}

/// A copy of certain objects shows the slot value, which the raw result cannot hold.
fn copy_value(d: ExprDef, raw: Raw, copies: bool, items: &[Slot]) -> Value {
    if copies
        && matches!(
            d.kind,
            Kind::Circle
                | Kind::Conic
                | Kind::Segment
                | Kind::Line
                | Kind::Ray
                | Kind::FunctionNVar
        )
    {
        // an undefined copy keeps the element it had (`AlgoListElement`)
        let selected = matches!(raw, Raw::Num(v) if !v.is_nan());
        return items
            .first()
            .filter(|slot| selected && slot.kind == d.kind)
            .map_or(Value::Undefined, |slot| slot.value);
    }
    value(d, raw)
}

/// Element `k` of the list `list`, and its conic record.
pub(crate) fn list_element(
    c: &Construction,
    list: Id,
    k: usize,
) -> Option<(Slot, Option<crate::algo::conic_nd::ConicData>)> {
    let slot = list_slots(c, list)?.get(k)?;
    Some((slot.clone(), slot.conic(c)))
}

/// The conic a defined copy of a list element shows.
pub(crate) fn copied_conic(c: &Construction, id: Id) -> Option<crate::algo::conic_nd::ConicData> {
    element_slot(c, id)?.conic(c)
}

/// The class of a conic list selection can change when no object reads it.
pub(crate) fn indexed_conic_kind(c: &Construction, def: ExprDef) -> Kind {
    let e = entry(c, def);
    if e.indexes_conic()
        && e.items
            .first()
            .is_some_and(|slot| slot.kind == Kind::ImplicitCurve)
    {
        Kind::ImplicitCurve
    } else {
        Kind::Conic
    }
}

/// Adds a live dependency for an inline command argument of the given kind.
pub(crate) fn argument_object(c: &mut Construction, text: &str, label: &str, kind: Kind) -> bool {
    let Ok(parsed) = parse::parse_argument(c, text) else {
        return false;
    };
    // A vector expression is a vector: where a point is asked it is
    // refused, as the command that asked refuses a vector, and the other
    // way round.
    let vector = argument_is_vector(c, &parsed);
    let kind = match (kind, parsed.tys[parsed.root as usize]) {
        (Kind::Number, Ty::Num(1)) => Kind::Angle,
        (Kind::Number, Ty::Num(_))
        | (Kind::List, Ty::List(_))
        | (Kind::Boolean, Ty::Bool)
        | (Kind::Text, Ty::Text)
        | (Kind::Point, Ty::Complex) => kind,
        (Kind::Vector, Ty::Vec) if vector => kind,
        (Kind::Point, Ty::Vec) if !vector => kind,
        _ => return false,
    };
    !parsed.uses_var && add(c, label, parsed, kind).is_ok()
}

/// Whether `text` is a point typed in place, such as `(1, 2)`.
pub(crate) fn is_point_argument(c: &Construction, text: &str) -> bool {
    parse::parse_argument(c, text).is_ok_and(|parsed| {
        parsed.tys[parsed.root as usize] == Ty::Vec
            && !parsed.uses_var
            && !argument_is_vector(c, &parsed)
    })
}

/// Whether the argument supplies an evaluate flag, including comparisons.
pub(crate) fn is_boolean_argument(c: &Construction, text: &str) -> bool {
    parse::parse_argument(c, text)
        .is_ok_and(|parsed| parsed.tys[parsed.root as usize] == Ty::Bool && !parsed.uses_var)
}

/// Whether `text` is a number typed in place, such as `n + 1`.
pub(crate) fn is_number_argument(c: &Construction, text: &str) -> bool {
    parse::parse_argument(c, text).is_ok_and(|parsed| {
        matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) && !parsed.uses_var
    })
}

/// Builds a list from resolved arguments whose hidden labels cannot be written
/// in an expression.
pub(crate) fn list_of_objects(
    c: &mut Construction,
    label: &str,
    ids: Vec<Id>,
) -> Result<Id, String> {
    let count = u32::try_from(ids.len()).map_err(|_| "too many arguments")?;
    let root = count.checked_mul(2).ok_or("too many arguments")?;
    if u64::from(root) + 1 > parse::MAX_COST {
        return Err("too many arguments".into());
    }
    let mut nodes = Vec::with_capacity(root as usize + 1);
    nodes.extend(ids.iter().copied().map(Node::Obj));
    nodes.extend(ids.iter().enumerate().map(|(i, &id)| {
        if list::object_kind(c.kind(id)) {
            Node::ItemObject(id)
        } else {
            Node::Item(i as u32)
        }
    }));
    nodes.push(Node::List(count, count));
    let (tys, depth, cost, vars) = types::check(c, &nodes, root)?;
    let mut parents = ids.clone();
    parents.sort_unstable();
    parents.dedup();
    let parsed = parse::Parsed {
        lits: vec![Lit::default(); nodes.len()],
        nodes,
        tys,
        root,
        parents,
        inputs: ids,
        uses_var: false,
        uses_y: false,
        depth: depth[root as usize],
        cost: cost[root as usize],
        vars: vars[root as usize],
    };
    add(c, label, parsed, Kind::List)
}

pub(crate) fn inequality_vertex_list(c: &mut Construction, anchor: Id) -> Option<String> {
    let nodes = [Node::Obj(anchor), Node::InequalityVertices(0)];
    let parsed = reparse(c, Kind::List, &nodes, &[Lit::default(), Lit::default()], 1)?;
    let label = format!("\0arg{}", c.len());
    add(c, &label, parsed, Kind::List).ok()?;
    Some(label)
}

/// Evaluates a self-contained scalar argument without adding a construction
/// object. The second result marks a value entered with an angle dimension.
pub(crate) fn constant_number(c: &Construction, text: &str) -> Option<(f64, bool)> {
    let parsed = parse::parse(c, text).ok()?;
    if parsed.uses_var || !parsed.parents.is_empty() {
        return None;
    }
    finite_scalar(c, parsed)
}

/// Whether `text` is an angle expression (`30°`, `α + 1°`).
pub fn is_angle_expression(c: &Construction, text: &str) -> bool {
    parse::parse(c, text).is_ok_and(|parsed| parsed.tys[parsed.root as usize] == Ty::Num(1))
}

/// Evaluates the input of a numeric tool dialog against the current
/// construction without creating objects. An angle result is in radians.
pub fn dialog_number(c: &Construction, text: &str) -> Option<(f64, bool)> {
    const LIMIT: usize = 4096;
    if text.len() > LIMIT {
        return None;
    }
    let parsed = parse::parse(c, text).ok()?;
    if parsed.uses_var || parsed.uses_y || !matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) {
        return None;
    }
    let end = eval::work_done().saturating_add(LIMIT as u64);
    eval::with_work_deadline(end, || finite_scalar(c, parsed))
}

fn finite_scalar(c: &Construction, parsed: parse::Parsed) -> Option<(f64, bool)> {
    let entry = Entry::new(c, parsed, false);
    let (raw, _) = eval::root(c, &entry, None);
    match raw {
        Raw::Num(v) if v.is_finite() => Some((v, entry.root_ty() == Ty::Num(1))),
        _ => None,
    }
}

/// The current value of a parsed numeric tree, reading the current values of
/// its objects.
pub(crate) fn value_of_tree(c: &Construction, parsed: &parse::Parsed) -> Option<f64> {
    let entry = Entry::new(c, parsed.clone(), false);
    match eval::root(c, &entry, None).0 {
        Raw::Num(v) => Some(v),
        _ => None,
    }
}

/// Reads the current value of a numeric argument without adding an object.
pub(crate) fn spreadsheet_coordinate(
    c: &Construction,
    text: &str,
    budget: &mut usize,
) -> Result<Option<f64>, String> {
    let Some(parsed) = parse::parse_spreadsheet_coordinate(c, text, budget)? else {
        return Ok(None);
    };
    if parsed.uses_var || parsed.uses_y || !matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) {
        return Ok(None);
    }
    crate::spreadsheet::charge(budget, parsed.cost as usize)?;
    Ok(value_of_tree(c, &parsed))
}

/// Prepares a numeric presentation expression without adding a graph object.
pub(crate) fn presentation_number(c: &Construction, text: &str) -> Option<Box<Entry>> {
    let parsed = parse::parse_argument(c, text).ok()?;
    if parsed.uses_var
        || parsed.uses_y
        || !matches!(parsed.tys[parsed.root as usize], Ty::Num(_) | Ty::Bool)
    {
        return None;
    }
    Some(Box::new(Entry::new(c, parsed, false)))
}

pub(crate) const MAX_PRESENTATION_WORK: u64 = 2048;

pub(crate) fn presentation_value(c: &Construction, entry: &Entry) -> Option<f64> {
    evaluate_presentation(c, entry, MAX_PRESENTATION_WORK)
}

fn evaluate_presentation(c: &Construction, entry: &Entry, work: u64) -> Option<f64> {
    tracked_presentation(c, entry, work, &mut None)
}

fn tracked_presentation(
    c: &Construction,
    entry: &Entry,
    work: u64,
    memory: &mut Option<eval::StepMemory>,
) -> Option<f64> {
    let work = work.min(MAX_PRESENTATION_WORK);
    let deadline = work_done().saturating_add(work);
    with_evaluation_budget(work, || {
        let lists = reads_list(&entry.nodes, &entry.tys).then(|| eval::Lists::new(Vec::new()));
        let tracking = lists
            .as_ref()
            .filter(|_| memory.is_some())
            .map(|l| &l.step_cache().memory);
        if let Some(slot) = tracking {
            slot.replace(memory.take());
        }
        let result = eval::root(c, entry, lists.as_ref()).0;
        if let Some(slot) = tracking {
            *memory = slot.take();
        }
        match result {
            Raw::Num(value)
                if work_done() <= deadline && !lists.is_some_and(|lists| lists.over()) =>
            {
                Some(value)
            }
            _ => None,
        }
    })
}

/// Evaluates a number used by saved presentation within its remaining budget.
pub fn numeric_style_value(c: &Construction, text: &str, work: u64) -> Option<f64> {
    let entry = presentation_number(c, text)?;
    entry
        .nodes
        .iter()
        .all(|node| {
            arithmetic_node(node)
                || matches!(
                    node,
                    Node::List(..)
                        | Node::Item(..)
                        | Node::ItemObject(..)
                        | Node::Range(..)
                        | Node::Seq(..)
                        | Node::Local(..)
                        | Node::Call(CallOp::SumFold, ..)
                        | Node::ListOp(
                            ListOp::Element(_)
                                | ListOp::ObjectIndex(_)
                                | ListOp::Variance
                                | ListOp::SampleVariance
                                | ListOp::Sd
                                | ListOp::SampleSd
                                | ListOp::Length
                                | ListOp::Sum
                                | ListOp::Mean
                                | ListOp::Product
                                | ListOp::Min
                                | ListOp::Max
                                | ListOp::Median,
                            ..,
                        )
                )
        })
        .then(|| evaluate_presentation(c, &entry, work))
        .flatten()
}

/// The objects a presentation expression reads.
pub(crate) fn argument_number(c: &Construction, text: &str) -> Option<f64> {
    let parsed = parse::parse_argument(c, text).ok()?;
    if parsed.uses_var || parsed.uses_y || !matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) {
        return None;
    }
    value_of_tree(c, &parsed)
}

/// [`argument_number`] for arithmetic this evaluation runs in full, which
/// tells a tree it does not support from inputs that are undefined right
/// now. `None` when the text is no numeric argument over the construction,
/// or when its tree holds a node outside plain arithmetic: a list, a text,
/// a command computed in a list or by the computer algebra code, anything
/// [`argument_number`] leaves undefined whatever the inputs. Otherwise the
/// current value, `NaN` while an input is undefined.
pub(crate) fn arithmetic_number(c: &Construction, text: &str) -> Option<f64> {
    let parsed = arithmetic_argument(c, text)?;
    if !matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) {
        return None;
    }
    value_of_tree(c, &parsed)
}

/// A dynamic colour channel accepts booleans as 0 or 1 (`GeoNumberValue`).
pub fn arithmetic_color_channel(c: &Construction, text: &str) -> Option<f64> {
    let parsed = arithmetic_argument(c, text)?;
    matches!(parsed.tys[parsed.root as usize], Ty::Num(_) | Ty::Bool)
        .then(|| value_of_tree(c, &parsed))?
}

/// The value of a numeric expression that reads no object and that GeoGebra
/// evaluates without an algorithm: a literal, `π`, `e`, `∞`, `?`, an angle,
/// and arithmetic or a function over such values (`3 + 5`, `sqrt(2)`,
/// `90°`, `nCr(5,2)`). `None` for anything that names an object or a cell,
/// uses `x`, holds a command GeoGebra computes with an algorithm (so that
/// `Max(1,2)` is dependent), a list, a text or a comparison, or whose
/// evaluation exceeds its work budget.
pub(crate) fn independent_number(c: &Construction, text: &str) -> Option<f64> {
    let parsed = parse::parse_argument(c, text).ok()?;
    let arithmetic = |node: &Node| match node {
        Node::Num(_) | Node::MinusOne | Node::Degree | Node::AngleLiteral(_) | Node::Un(..) => true,
        // GeoGebra computes the two-number commands with an algorithm, so
        // their result is dependent even over constants (as
        // `dependent_list_item` decides).
        Node::Bin(op, ..) => !op.is_command(),
        Node::BetaIncomplete { .. } => true,
        _ => false,
    };
    if parsed.uses_var
        || parsed.uses_y
        || !parsed.parents.is_empty()
        || !parsed.inputs.is_empty()
        || !matches!(parsed.tys[parsed.root as usize], Ty::Num(_))
        || !parsed.nodes.iter().all(arithmetic)
    {
        return None;
    }
    let entry = Entry::new(c, parsed, false);
    with_evaluation_budget(MAX_INDEPENDENT_WORK, || {
        match eval::root(c, &entry, None).0 {
            Raw::Num(value) => Some(value),
            _ => None,
        }
    })
}

/// Work allowed for one [`independent_number`].
const MAX_INDEPENDENT_WORK: u64 = 2048;

mod detached_step;
pub use detached_step::{detached_point_step, detached_slider_input, detached_slider_label};
mod point_increment;
use point_increment::point_list_increment;

/// The form of a validated point increment and the lists it requires.
pub enum PointIncrement {
    Scalar,
    ListLength(Id),
    ListExpression(Vec<Id>),
    /// A valid expression with a nonnumeric result at XML read time.
    ConstantNaN,
}

/// Validates a saved point increment without changing the construction.
/// Explicit bracketed `Length` and `Sum` calls can read a named
/// list when the construction has an object with the command name.
/// List evaluation spends the remaining style budget.
pub fn validate_point_increment(
    c: &Construction,
    text: &str,
    remaining: u64,
) -> Result<Option<PointIncrement>, &'static str> {
    check_point_increment(c, text, remaining, true)
}

/// Checks an already attached expression before writing it. A change of
/// element type may make a live number undefined until the next edit.
/// Its lists must remain attached until an XML read chooses a new type.
pub fn validate_live_point_increment(
    c: &Construction,
    text: &str,
    remaining: u64,
) -> Result<Option<PointIncrement>, &'static str> {
    check_point_increment(c, text, remaining, false)
}

fn check_point_increment(
    c: &Construction,
    text: &str,
    remaining: u64,
    initial: bool,
) -> Result<Option<PointIncrement>, &'static str> {
    // Inline constructions in the saved expression are resolved while
    // parsing. Keep them under the same deadline as the numeric tree.
    with_evaluation_budget(remaining.min(MAX_PRESENTATION_WORK), || {
        validated_step(c, text, remaining, initial)
    })
}

fn validated_step(
    c: &Construction,
    text: &str,
    remaining: u64,
    initial: bool,
) -> Result<Option<PointIncrement>, &'static str> {
    let Ok(parsed) = parse::parse_point_increment(c, text) else {
        return Ok(None);
    };
    let non_numeric = point_increment::non_numeric_result(&parsed);
    if parsed.uses_y
        || (!non_numeric
            && !matches!(
                point_increment::step_operand(c, &parsed, parsed.root),
                Ty::Num(_) | Ty::Bool
            ))
    {
        return Ok(None);
    }
    let increment = if point_increment::reads_step_list(c, &parsed) {
        let Some(increment) = point_list_increment(c, &parsed) else {
            return Ok(None);
        };
        increment
    } else {
        PointIncrement::Scalar
    };
    match increment {
        // A standalone length needs only the type of its named operand.
        PointIncrement::ListLength(_) => return Ok(Some(increment)),
        _ if remaining == 0 => return Ok(None),
        PointIncrement::Scalar => {
            let entry = Entry::new(c, parsed, false);
            if initial && non_numeric {
                let lists = eval::Lists::new(Vec::new());
                eval::root(c, &entry, Some(&lists));
                if lists.over() {
                    return Err("the point increment exceeds the style evaluation budget");
                }
                return Ok(Some(PointIncrement::ConstantNaN));
            }
            return Ok(evaluate_presentation(c, &entry, remaining).map(|_| increment));
        }
        PointIncrement::ListExpression(_) => {}
        PointIncrement::ConstantNaN => return Ok(Some(increment)),
    }
    with_evaluation_budget(remaining.min(MAX_PRESENTATION_WORK), || {
        use point_increment::ResultClass;
        let entry = Entry::new(c, parsed, false);
        let lists = eval::Lists::new(Vec::new());
        let class = if initial {
            point_increment::class_at_read(c, &entry, &lists)
        } else {
            ResultClass::Number
        };
        let value = eval::root(c, &entry, Some(&lists)).0;
        if lists.over() {
            return Err("the point increment exceeds the style evaluation budget");
        }
        if class == ResultClass::Invalid {
            return Ok(None);
        }
        if initial && (non_numeric || class == ResultClass::Other) {
            return Ok(Some(PointIncrement::ConstantNaN));
        }
        Ok((non_numeric || matches!(value, Raw::Num(_))).then_some(increment))
    })
}

/// The current value of a point increment (`GeoPointND.getVerticalIncrement`):
/// arithmetic, or the list reads [`validate_point_increment`] accepts,
/// within one evaluation's work. `None` for anything else.
pub fn point_increment_value(c: &Construction, text: &str) -> Option<f64> {
    with_evaluation_budget(MAX_PRESENTATION_WORK, || current_step(c, text))
}

fn current_step(c: &Construction, text: &str) -> Option<f64> {
    parsed_step_value(c, parse::parse_point_increment(c, text).ok()?, &mut None)
}

fn parsed_step_value(
    c: &Construction,
    parsed: parse::Parsed,
    memory: &mut Option<eval::StepMemory>,
) -> Option<f64> {
    if parsed.uses_y {
        return None;
    }
    if point_increment::non_numeric_result(&parsed) {
        // An existing numeric step survives a temporary nonnumeric
        // element and can recover after the next index change.
        point_list_increment(c, &parsed)?;
        let lists = eval::Lists::new(Vec::new());
        let conditional =
            !parsed.uses_var && matches!(parsed.nodes[parsed.root as usize], Node::If(..));
        let value = eval::root(c, &Entry::new(c, parsed, false), Some(&lists)).0;
        return (!lists.over()).then_some(match value {
            Raw::Num(n) if conditional => n,
            _ => f64::NAN,
        });
    }
    if !matches!(
        point_increment::step_operand(c, &parsed, parsed.root),
        Ty::Num(_) | Ty::Bool
    ) {
        return None;
    }
    if point_increment::reads_step_list(c, &parsed) {
        point_list_increment(c, &parsed)?;
    }
    tracked_presentation(
        c,
        &Entry::new(c, parsed, false),
        MAX_PRESENTATION_WORK,
        memory,
    )
}

pub(crate) mod point_anchor;

/// Whether the parser cannot read `text` and misses an object that it names. A list or a command
/// hides which of its inputs is missing, so each name is asked for by itself.
pub fn names_missing_object(c: &Construction, text: &str) -> bool {
    let fails = |text: &str, error: &str| {
        parse::parse_argument(c, text).is_err_and(|message| message.starts_with(error))
    };
    let bound = crate::bound::Bound::of_saved_text(text, false);
    let missing = |token: lex::Token| match &token.tok {
        lex::Tok::Name { text: name, .. } if bound.binds(name, token.start) => false,
        lex::Tok::Name { text: name, call } if !call => fails(name, "unknown object `"),
        // `B(2)` of a missing `B` reads as a command.
        lex::Tok::Name { text: name, .. } => {
            !is_expression_command(name) && fails(&format!("{name}(1)"), "unknown command `")
        }
        _ => false,
    };
    fails(text, "") && lex::tokens(text).is_ok_and(|tokens| tokens.into_iter().any(missing))
}

fn anchor_argument(c: &Construction, text: &str) -> Option<Parsed> {
    let parsed = parse::parse_argument(c, text).ok()?;
    if parsed.uses_var
        || parsed.uses_y
        || !parsed.nodes.iter().all(|node| {
            arithmetic_node(node)
                || matches!(
                    node,
                    Node::List(..)
                        | Node::Item(..)
                        | Node::ItemObject(..)
                        | Node::ListOp(
                            ListOp::Element(_)
                                | ListOp::ObjectIndex(_)
                                | ListOp::Reverse
                                | ListOp::First
                                | ListOp::Last
                                | ListOp::Join
                                | ListOp::Sort,
                            ..
                        )
                        | Node::Call(CallOp::Take, ..)
                )
        })
    {
        return None;
    }
    Some(parsed)
}

fn arithmetic_point(c: &Construction, text: &str) -> Option<Parsed> {
    // Point(list) may denote coordinates instead of a path. The path
    // evaluator in point_anchor distinguishes both without a list scan
    // during dependency discovery.
    if let Some((name, args)) = crate::script::split_call(text) {
        if name == "Point"
            && matches!(args.as_slice(), [arg] if c.id(arg).is_some_and(|id|c.kind(id)==Kind::List))
        {
            return None;
        }
        // Use the metered graph solver for both a named function and
        // an inline derivative in a start-point expression.
        if name == "ClosestPoint"
            && args.len() == 2
            && args
                .iter()
                .any(|arg| c.id(arg).is_some_and(|id| c.kind(id) == Kind::Function))
        {
            return None;
        }
    }
    let parsed = anchor_argument(c, text)?;
    (matches!(parsed.tys[parsed.root as usize], Ty::Vec | Ty::Complex)
        && !argument_is_vector(c, &parsed))
    .then_some(parsed)
}

/// Checks a saved point attachment without creating a construction object.
pub fn arithmetic_point_inputs(c: &Construction, text: &str) -> Option<Vec<Id>> {
    let normalized = crate::script::normalize_calls(c, text);
    let text = normalized.as_deref().unwrap_or(text);
    // Inline geometry commands register the objects they read as parents.
    // The parser's inputs alone omit the arguments of e.g. Intersect(g,h).
    arithmetic_point(c, text)
        .map(|p| p.parents)
        .or_else(|| point_anchor::nested(c, text, false).map(|(inputs, _)| inputs))
}

/// Read an inline start point under the same work limit as other display
/// expressions. A missing input detaches it; a temporarily undefined point
/// remains attached and can become defined again on the next edit.
pub fn arithmetic_point_value(c: &Construction, text: &str) -> Option<Value> {
    let normalized = crate::script::normalize_calls(c, text);
    let text = normalized.as_deref().unwrap_or(text);
    let Some(parsed) = arithmetic_point(c, text) else {
        return point_anchor::nested(c, text, true).map(|(_, value)| value);
    };
    let entry = Entry::new(c, parsed, false);
    Some(with_evaluation_budget(MAX_PRESENTATION_WORK, || {
        let lists = reads_list(&entry.nodes, &entry.tys).then(|| eval::Lists::new(Vec::new()));
        match eval::root(c, &entry, lists.as_ref()).0 {
            Raw::Vec(x, y) | Raw::Complex(x, y)
                if x.is_finite() && y.is_finite() && !lists.as_ref().is_some_and(|l| l.over()) =>
            {
                Value::Point { x, y }
            }
            _ => Value::Undefined,
        }
    }))
}

fn arithmetic_argument(c: &Construction, text: &str) -> Option<parse::Parsed> {
    let parsed = parse::parse_argument(c, text).ok()?;
    if parsed.uses_var
        || parsed.uses_y
        || !parsed.nodes.iter().all(arithmetic_node)
        || reads_list(&parsed.nodes, &parsed.tys)
    {
        return None;
    }
    Some(parsed)
}

fn arithmetic_node(node: &Node) -> bool {
    matches!(
        node,
        Node::Num(_)
            | Node::MinusOne
            | Node::Degree
            | Node::AngleLiteral(_)
            | Node::Obj(_)
            | Node::Bool(_)
            | Node::Un(..)
            | Node::Bin(..)
            | Node::If(..)
            | Node::Cmd(..)
            | Node::Apply(..)
            | Node::Tuple(..)
            | Node::Polar(..)
            | Node::ObjectDefined(_)
            | Node::IntervalBound(..)
            | Node::Defined(..)
    )
}

/// Defines `name = rhs` as an expression. `vector_label` tells whether a
/// coordinate result is a vector (lower-case label) or a point. An
/// expression in `x` defines a function, as `b = x + 1` does in GeoGebra.
pub(crate) fn define(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    vector_label: bool,
) -> Result<Id, String> {
    define_with_coordinates(c, name, rhs, Some(vector_label))
}

/// Whether an expression saved as a point needs its saved type to choose
/// the complex arithmetic of `AlgebraProcessor.processExpressionNode`.
pub fn needs_point_context(c: &Construction, rhs: &str) -> bool {
    forced_point_expression(c, rhs).is_some()
}

pub(crate) fn define_complex_point(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Id, String>> {
    let parsed = forced_point_expression(c, rhs)?;
    Some(add(c, name, parsed, Kind::Point).inspect(|&id| c.remember_construction_source(id, rhs)))
}

fn forced_point_expression(c: &Construction, rhs: &str) -> Option<Parsed> {
    let source = rhs.as_bytes();
    if !rhs.contains('√')
        && ![
            b"sqrt".as_slice(),
            b"nroot",
            b"asin",
            b"acos",
            b"arcsin",
            b"arccos",
        ]
        .into_iter()
        .any(|name| {
            source
                .windows(name.len())
                .any(|part| part.eq_ignore_ascii_case(name))
        })
    {
        return None;
    }
    let mut parsed = parse::parse(c, rhs).ok()?;
    let root = parsed.root as usize;
    if parsed.uses_var || parsed.uses_y || !matches!(parsed.tys[root], Ty::Num(_) | Ty::Vec) {
        return None;
    }
    let (types, depth, cost, vars) =
        types::check_forced_point(c, &parsed.nodes, parsed.root).ok()?;
    if types[root] != Ty::Complex || depth[root] > parse::MAX_DEPTH || cost[root] > parse::MAX_COST
    {
        return None;
    }
    parsed.tys = types;
    (parsed.depth, parsed.cost, parsed.vars) = (depth[root], cost[root], vars[root]);
    Some(parsed)
}

pub(crate) fn define_saved_argument(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Result<Id, String> {
    define_with_coordinates(c, name, rhs, None)
}

fn define_with_coordinates(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    vector_label: Option<bool>,
) -> Result<Id, String> {
    let start = c.checkpoint();
    eval::take_thrown();
    let result = define_object(c, name, rhs, vector_label);
    if eval::take_thrown() {
        if result.is_ok() {
            c.discard_since(start);
        }
        return Err(format!("`{rhs}` fails in the reference"));
    }
    result
}

fn define_object(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    vector_label: Option<bool>,
) -> Result<Id, String> {
    if let Some(result) = define_plane_inequality(c, name, rhs) {
        return result;
    }
    if let Some(result) = function_comparison(c, name, rhs) {
        return result;
    }
    if let Some(id) = mixed_function_fold(c, name, rhs) {
        return Ok(id);
    }
    if let Some(result) = function_list(c, name, rhs) {
        return result;
    }
    let start = c.checkpoint();
    if let Some(text) = element_function_list(c, rhs).or_else(|| factored_list_element(c, rhs)) {
        let result = define_object(c, name, &text, vector_label);
        if result.is_err() {
            c.discard_since(start);
        }
        return result;
    }
    let mut parsed = match parse::parse(c, rhs) {
        Ok(parsed) => parsed,
        Err(error) => match parse::parse_equation(c, rhs) {
            // A labelled slope can use both coordinate variables, as an
            // inline argument to Locus or SlopeField already can.
            Ok(parsed)
                if parsed.uses_var
                    && parsed.uses_y
                    && matches!(
                        parsed.tys[parsed.root as usize],
                        Ty::Num(_) | Ty::List(Elem::Num)
                    ) =>
            {
                parsed
            }
            _ => return Err(error),
        },
    };
    if matches!(
        parsed.nodes[parsed.root as usize],
        Node::If(IfMode::Algo, ..)
    ) && !parsed.uses_var
        && !parsed.uses_y
        && parsed
            .nodes
            .iter()
            .any(|node| matches!(node, Node::ApplyN(..)))
    {
        if let Some(result) = parameters::define_call_choices(c, name, rhs, vector_label) {
            if result.is_err() {
                c.discard_since(start);
            }
            return result;
        }
    }
    if commands::text::simplify_argument(&parsed.nodes, parsed.root).is_some() {
        let entry = Entry::new(c, parsed, false);
        if eval::text_root(c, &entry, None, false, None).2 {
            return Err("`Simplify` needs a text that is not empty".into());
        }
        return add_entry(c, name, entry, Kind::Text, AngleStyle::Unbounded, false)
            .map_err(|error| error.to_string());
    }
    if parsed.uses_var {
        if parsed.tys[parsed.root as usize] == Ty::List(Elem::Num) {
            return range_functions::functions(c, name, &parsed);
        }
        if parsed.uses_y && matches!(parsed.nodes[parsed.root as usize], Node::Cas(..)) {
            return add(c, name, parsed, Kind::FunctionNVar);
        }
        // an expression in `x` and `y` is a function of both
        // (`AlgebraProcessor.processFunctionNVar`)
        if parsed.uses_var
            && parsed.uses_y
            && matches!(parsed.tys[parsed.root as usize], Ty::Num(_))
        {
            return two_variable_function(c, name, parsed);
        }
        // a right side that names functions and no `x` (`If(a > 0, f, g)`)
        let reads = !names_x(rhs) && read_function(&parsed.nodes).is_some();
        if reads
            && parsed
                .lits
                .iter()
                .any(|lit| matches!(lit, Lit::FunctionOperand))
        {
            return function_with_variable(c, name, parsed, "x");
        }
        let id = function(c, name, parsed, false)?;
        if reads {
            set_variable(c, id, Some(Variable::Read));
        }
        return Ok(id);
    }
    // `Sum` or `Product` of a point or vector expression over a range
    // (`AlgoFoldExpression`): the result has the class of the expression,
    // whatever the label is.
    let vector_label = match parsed.nodes[parsed.root as usize] {
        // AlgoListElement copies the selected class even when the label
        // is lower case for a point or upper case for a vector.
        Node::ListOp(ListOp::Element(Some(k @ (Kind::Point | Kind::Vector))), ..) => {
            Some(k == Kind::Vector)
        }
        Node::ListOp(ListOp::ApplyMatrixCoordinates { vector }, ..) => Some(vector),
        // a complex number folds to a point (`setForcePoint`)
        Node::Call(CallOp::Fold | CallOp::SumFold, first, _) => {
            Some(parsed.tys[first as usize] != Ty::Complex && folds_to_vector(c, &parsed, first))
        }
        _ => vector_label,
    };
    // A direct reference is a dependent copy (AlgoDependentGeoCopy).
    // For a function of one variable the argument is supplied below.
    if let Node::Obj(id) | Node::FunctionObject(id) = parsed.nodes[parsed.root as usize] {
        let kind = c.kind(id);
        if list::is_element_object(kind) && kind != Kind::Function && !c.awaits_first_label(id) {
            parsed.nodes[parsed.root as usize] = Node::ItemObject(id);
            return add(c, name, parsed, kind);
        }
    }
    // `Element(list, n)` of a curve, a function, a polygon, a polyline, an arc or a sector
    // copies that element and has its class.
    let element = match parsed.nodes[parsed.root as usize] {
        Node::Iteration {
            collect: false,
            kind,
            ..
        } => kind,
        Node::ListOp(
            ListOp::Element(Some(kind))
            | ListOp::ObjectIndex(Some(kind))
            | ListOp::SelectedElement(kind),
            ..,
        ) if list::is_element_object(kind) => Some(kind),
        _ => None,
    };
    let kind = match (parsed.tys[parsed.root as usize], element) {
        (Ty::Num(1), _) => Kind::Angle,
        (Ty::Num(_), _) => Kind::Number,
        // a complex number is a point whatever the label (`setForcePoint`)
        (Ty::Complex, _) => Kind::Point,
        (Ty::Vec, _) if vector_label.unwrap_or_else(|| argument_is_vector(c, &parsed)) => {
            Kind::Vector
        }
        (Ty::Vec, _) => Kind::Point,
        (Ty::Bool, _) => Kind::Boolean,
        (Ty::List(_), _) => Kind::List,
        (Ty::Object, Some(Kind::Circle))
            if matches!(
                parsed.nodes[parsed.root as usize],
                Node::ListOp(ListOp::ObjectIndex(_), ..)
            ) =>
        {
            Kind::Conic
        }
        (Ty::Object, Some(kind)) => kind,
        (Ty::Object, None) => {
            return Err("this object cannot be assigned as an expression".into());
        }
        (Ty::Text, _) => Kind::Text,
        (Ty::Function, Some(kind)) => kind,
        // `g = f` is the function `f` read at the variable
        // (`FunctionExpander`)
        (Ty::Function, _) => match parsed.nodes[parsed.root as usize] {
            Node::FunctionObject(f) if c.kind(f) == Kind::Function => {
                let nodes = [Node::Var, Node::Apply(f, 0)];
                let parsed = reparse(
                    c,
                    Kind::Function,
                    &nodes,
                    &[Lit::default(), Lit::default()],
                    1,
                )
                .ok_or("a function needs an argument")?;
                let id = function(c, name, parsed, false)?;
                set_variable(c, id, Some(Variable::Read));
                return Ok(id);
            }
            _ => return Err("a function needs an argument".into()),
        },
    };
    let literal_list = matches!(parsed.nodes[parsed.root as usize], Node::List(..))
        && rhs.starts_with('{')
        && rhs.len() <= crate::spreadsheet::MAX_INPUT_BYTES;
    let id = add(c, name, parsed, kind)?;
    if literal_list {
        if let Def::Expr(def) = c.def(id) {
            c.exprs.entries[def.index as usize].literal_list_source = Some(rhs.into());
        }
    }
    Ok(id)
}

/// An anonymous function in a list literal is an independent item
/// exactly when its formula has no reference to a construction object.
pub(crate) fn independent_list(c: &Construction, id: Id) -> bool {
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let e = entry(c, d);
    matches!(e.nodes[e.root as usize], Node::List(..))
        && c.reads(id)
            .iter()
            .all(|&item| c.label(item).starts_with("\0function") && c.reads(item).is_empty())
}

/// The expression of an item of a list literal.
fn list_item(e: &Entry, item: u32) -> Node {
    match e.nodes[item as usize] {
        Node::Item(value) => e.nodes[value as usize],
        node => node,
    }
}

/// Whether `d` is a list literal with an object in it. The reference's list
/// holds the object itself (`AlgoDependentList`), so its new value is in the
/// list before the list is updated.
pub(crate) fn lists_objects(c: &Construction, d: ExprDef) -> bool {
    let e = entry(c, d);
    let mut pending = vec![e.nodes[e.root as usize]];
    while let Some(node) = pending.pop() {
        match node {
            Node::List(first, len) => {
                pending.extend((first..first + len).map(|item| list_item(e, item)))
            }
            Node::Obj(_) | Node::ItemObject(_) | Node::FunctionObject(_) => {
                return matches!(e.nodes[e.root as usize], Node::List(..));
            }
            _ => {}
        }
    }
    false
}

/// Names the list whose next update only takes the new values of the objects
/// in it, or `None` once that is done: the list waits for its own update, and
/// so do the algorithms of its other elements.
pub(crate) fn set_waiting_list(c: &mut Construction, list: Option<ExprDef>) {
    c.exprs.waiting_list = list.map(|d| d.index);
}

/// Puts the elements that the list literal `run` of `e` computes back into
/// `items`, as they were in `old`. `slots` and `old_slots` are the elements in
/// both. Returns whether the lists have the elements of the literal.
fn keep_computed_items(
    e: &Entry,
    run: (u32, u32),
    items: &mut Vec<Slot>,
    slots: (u32, u32),
    old: &[Slot],
    old_slots: (u32, u32),
) -> bool {
    let (first, len) = run;
    if slots.1 != len || old_slots.1 != len {
        return false;
    }
    for k in 0..len {
        let at = (slots.0 + k) as usize;
        let previous = &old[(old_slots.0 + k) as usize];
        let node = list_item(e, first + k);
        if matches!(
            node,
            Node::Obj(_) | Node::ItemObject(_) | Node::FunctionObject(_)
        ) {
            continue;
        }
        if let (Node::List(first, len), Some(slots), Some(old_slots)) =
            (node, items[at].run(), previous.run())
        {
            if keep_computed_items(e, (first, len), items, slots, old, old_slots) {
                continue;
            }
        }
        items[at] = previous.clone();
        if let Some((start, len)) = previous.run() {
            items[at].start = items.len() as u32;
            list::copy_tree(old, start, len, items, None);
        }
    }
    true
}

pub(crate) fn literal_list_source(c: &Construction, id: Id) -> Option<&str> {
    let Def::Expr(def) = c.def(id) else {
        return None;
    };
    entry(c, def).literal_list_source.as_deref()
}

pub(crate) fn define_plane_inequality(
    c: &mut Construction,
    label: &str,
    rhs: &str,
) -> Option<Result<Id, String>> {
    if !rhs.contains(['<', '>']) || !rhs.contains('y') {
        return None;
    }
    let mut parsed = parse::parse_equation(c, rhs).ok()?;
    if !parsed.uses_y || parsed.tys[parsed.root as usize] != Ty::Bool {
        return None;
    }
    parsed.nodes.push(Node::SystemFunction(2, parsed.root));
    parsed.lits.push(Lit::default());
    parsed.tys.push(Ty::Bool);
    parsed.root = parsed.nodes.len() as u32 - 1;
    Some(add(c, label, parsed, Kind::FunctionNVar))
}

/// The function of `x` and `y` whose body is `parsed`.
fn two_variable_function(
    c: &mut Construction,
    name: &str,
    mut parsed: parse::Parsed,
) -> Result<Id, String> {
    if !scalar_function_body(&parsed.nodes, &parsed.tys) {
        return Err("a list in a function is not supported".into());
    }
    let ty = parsed.tys[parsed.root as usize];
    parsed.nodes.push(Node::SystemFunction(2, parsed.root));
    parsed.lits.push(Lit::default());
    parsed.tys.push(ty);
    parsed.root = parsed.nodes.len() as u32 - 1;
    add(c, name, parsed, Kind::FunctionNVar)
}

/// ExpressionNode.evaluatesToVectorNotPoint, for an unlabelled 2D input.
fn argument_is_vector(c: &Construction, parsed: &parse::Parsed) -> bool {
    argument_is_vector_at(c, &parsed.nodes, &parsed.tys, parsed.root)
}

fn argument_is_vector_at(c: &Construction, nodes: &[Node], types: &[Ty], root: u32) -> bool {
    if types[root as usize] != Ty::Vec {
        return false;
    }
    // Visit the arena in order, even during parsing before the depth check.
    let mut permits_vector = Vec::with_capacity(root as usize + 1);
    for (node, ty) in nodes.iter().zip(types).take(root as usize + 1) {
        let read = |i: u32| permits_vector[i as usize];
        let permits = types::permits_vector(c, nodes, *node, *ty, read);
        permits_vector.push(permits);
    }
    permits_vector[root as usize]
}

/// `ExpressionNode.shouldEvaluateToGeoVector` for the expression at `at`
/// that `Sum` or `Product` folds over a range: whether the terms, and with
/// them the result, are vectors and not points. The left operand decides
/// (a number or a vector object makes a vector, a coordinate pair or a
/// point does not), and the right operand can only take the answer back:
/// a point object does, a coordinate pair leaves it as it is.
fn folds_to_vector(c: &Construction, parsed: &parse::Parsed, at: u32) -> bool {
    let number = |id: Id| matches!(c.kind(id), Kind::Number | Kind::Angle);
    let node = parsed.nodes[at as usize];
    // As the left operand, or as the whole expression.
    let left = |n: u32| match parsed.nodes[n as usize] {
        Node::Num(_) | Node::MinusOne | Node::Degree | Node::AngleLiteral(_) | Node::Local(..) => {
            true
        }
        Node::Obj(id) => c.kind(id) == Kind::Vector || number(id),
        Node::Cmd(def, _) => def.kind() == Kind::Vector,
        Node::Bin(..) | Node::Un(..) => folds_to_vector(c, parsed, n),
        _ => false,
    };
    match node {
        Node::Item(value) => folds_to_vector(c, parsed, value),
        Node::Obj(id) => c.kind(id) == Kind::Vector,
        Node::Un(_, a) => left(a),
        Node::Bin(_, a, b) => {
            left(a)
                && match parsed.nodes[b as usize] {
                    Node::Bin(..) | Node::Un(..) => folds_to_vector(c, parsed, b),
                    Node::Obj(id) => number(id) || c.kind(id) == Kind::Vector,
                    _ => true,
                }
        }
        Node::Cmd(def, _) => def.kind() == Kind::Vector,
        _ => false,
    }
}

/// Defines a coordinate expression with an explicit kind, regardless of
/// the label's case.
pub(crate) fn define_coordinates(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    vector: bool,
) -> Result<Id, String> {
    let parsed = parse::parse(c, rhs)?;
    if parsed.uses_var || !matches!(parsed.tys[parsed.root as usize], Ty::Vec | Ty::Complex) {
        return Err("expected a point or vector expression".into());
    }
    add(
        c,
        name,
        parsed,
        if vector { Kind::Vector } else { Kind::Point },
    )
}

/// The names in an expression, using the same token boundaries as the parser.
pub fn expression_names(source: &str) -> Vec<&str> {
    lexed_names(source).unwrap_or_default()
}

/// The names in an expression, or `None` when the lexer refuses the text.
pub fn lexed_names(source: &str) -> Option<Vec<&str>> {
    let names = lex::tokens(source)
        .ok()?
        .into_iter()
        .filter(|token| matches!(token.tok, lex::Tok::Name { .. }))
        .map(|token| &source[token.start..token.end])
        .collect();
    Some(names)
}

/// Coordinate variables resolved by the equation parser in a saved function
/// expression whose XML omitted the signature.
pub fn saved_function_coordinates(c: &Construction, source: &str) -> Option<(bool, bool)> {
    let parsed = parse::parse_equation(c, source).ok()?;
    Some((parsed.uses_var, parsed.uses_y))
}

/// The source expressions in a brace-delimited list literal.
pub fn list_literal_elements(source: &str) -> Option<Vec<&str>> {
    use lex::Tok;
    if !source.trim_start().starts_with('{') {
        return None;
    }
    let tokens = lex::tokens(source).ok()?;
    let (first, rest) = tokens.split_first()?;
    let (last, inner) = rest.split_last()?;
    if !matches!(first.tok, Tok::LBrace) || !matches!(last.tok, Tok::RBrace) {
        return None;
    }
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let (mut start, mut depth) = (first.end, 0usize);
    let mut elements = Vec::new();
    for token in inner {
        match token.tok {
            Tok::LParen | Tok::LBrace => depth += 1,
            Tok::RParen | Tok::RBrace => depth = depth.checked_sub(1)?,
            Tok::Comma if depth == 0 => {
                elements.push(source[start..token.start].trim());
                start = token.end;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    elements.push(source[start..last.start].trim());
    Some(elements)
}

/// Defines a named function. A constant right side (`f(x) = 3`) is still
/// a function.
pub(crate) fn define_function(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    variable: &str,
) -> Result<Id, String> {
    match variable {
        "x" => {
            let parsed = parse::named_body(c, rhs, variable)?;
            if let Some(result) = function_element(c, name, &parsed) {
                return result;
            }
            function_with_variable(c, name, parsed, variable)
        }
        "y" => {
            let parsed = parse::parse_parameter(c, rhs, "y")?;
            function(c, name, parsed, true)
        }
        _ => {
            let parsed = parse::named_body(c, rhs, variable)?;
            function_with_variable(c, name, parsed, variable)
        }
    }
}

/// `f(x) = Element(l, n)` whose list gives no element to copy (`{}`):
/// `AlgoListElement` makes the output the construction expects, a
/// function, and leaves it undefined, without a tree.
fn function_element(
    c: &mut Construction,
    name: &str,
    parsed: &parse::Parsed,
) -> Option<Result<Id, String>> {
    if parsed.uses_var || parsed.uses_y {
        return None;
    }
    let Node::ListOp(ListOp::Element(None | Some(Kind::Number)), list, index) =
        parsed.nodes[parsed.root as usize]
    else {
        return None;
    };
    let Node::Obj(id) = parsed.nodes[list as usize] else {
        return None;
    };
    if c.kind(id) != Kind::List || !matches!(c.value(id), Value::List { len: 0 } | Value::Undefined)
    {
        return None;
    }
    let mut nodes = parsed.nodes.clone();
    nodes[parsed.root as usize] = Node::ListOp(ListOp::Element(Some(Kind::Function)), list, index);
    // the copy is an object, not a function body (as `element_command`)
    let parsed = reparse(c, Kind::Point, &nodes, &parsed.lits, parsed.root)?;
    Some(add(c, name, parsed, Kind::Function))
}

/// `f == g`, `f != -g`, `l == f`: `==` and `!=` of two functions, or of a
/// function and a line, compare the objects (`ExpressionNode.isEqual`,
/// `GeoFunction.isEqualExtended`). An operand that is an expression in
/// functions with no `x` written is a function value
/// (`GeoFunction.operationSymb`), which a hidden function holds.
fn function_comparison(c: &mut Construction, name: &str, rhs: &str) -> Option<Result<Id, String>> {
    use lex::Tok;
    if names_x(rhs) {
        return None;
    }
    let tokens = lex::tokens(rhs).ok()?;
    let mut depth = 0usize;
    let mut split = None;
    for (k, token) in tokens.iter().enumerate() {
        match token.tok {
            Tok::LParen | Tok::LBrace => depth += 1,
            Tok::RParen | Tok::RBrace => depth = depth.saturating_sub(1),
            Tok::Equal | Tok::NotEqual if depth == 0 => {
                if split.is_some() {
                    return None;
                }
                split = Some(k);
            }
            _ => {}
        }
    }
    let token = &tokens[split?];
    let op = if token.tok == Tok::Equal {
        Bin::Equal
    } else {
        Bin::NotEqual
    };
    let sides = [&rhs[..token.start], &rhs[token.end..]];
    enum Side {
        Object(Node),
        Expression(parse::Parsed),
    }
    let side = |text: &str| -> Option<Side> {
        let parsed = parse::parse(c, text).ok()?;
        let root = parsed.nodes[parsed.root as usize];
        match root {
            Node::FunctionObject(id) if c.kind(id) == Kind::Function => {
                Some(Side::Object(Node::FunctionObject(id)))
            }
            Node::Obj(id) if matches!(c.kind(id), Kind::Function | Kind::Line) => {
                Some(Side::Object(Node::Obj(id)))
            }
            _ if parsed.uses_var
                && !parsed.uses_y
                && matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) =>
            {
                Some(Side::Expression(parsed))
            }
            _ => None,
        }
    };
    let [left, right] = [side(sides[0])?, side(sides[1])?];
    let line = |s: &Side| matches!(s, Side::Object(Node::Obj(id)) if c.kind(*id) == Kind::Line);
    if line(&left) && line(&right) {
        return None;
    }
    let start = c.checkpoint();
    let result = (|| {
        let mut nodes = Vec::with_capacity(3);
        for s in [left, right] {
            nodes.push(match s {
                Side::Object(node) => node,
                Side::Expression(parsed) => {
                    let label = format!("\0function{}", c.len());
                    Node::FunctionObject(function(c, &label, parsed, false)?)
                }
            });
        }
        nodes.push(Node::Bin(op, 0, 1));
        let lits = [Lit::default(), Lit::default(), Lit::default()];
        let parsed =
            reparse(c, Kind::Boolean, &nodes, &lits, 2).ok_or("cannot compare the functions")?;
        add(c, name, parsed, Kind::Boolean)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

/// A fold inside an expression supplies its own x unless a variable
/// of the surrounding function occurs outside the list. Desktop writes
/// the resulting header to XML, retaining the original list expression.
pub fn takes_fold_variable(c: &Construction, id: Id) -> bool {
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    c.kind(id) == Kind::Function && has_fold_variable(entry(c, d))
}

fn has_fold_variable(e: &Entry) -> bool {
    e.nodes.iter().enumerate().any(|(i, node)| {
            matches!(*node, Node::ListOp(ListOp::Sum | ListOp::Product, list, _)
                if i != e.root as usize && e.tys[list as usize] == Ty::List(Elem::Function))
        })
        // A list fold pushes an unused Var to signal that the result
        // is a function. Only actual operands take the declared name.
        && !e.nodes.iter().flat_map(children).any(|i| matches!(e.nodes[i as usize], Node::Var))
}

/// A standalone fold may be created undefined. In a larger expression
/// Desktop must have a function value to combine with its other operands.
/// Only check at creation: a later change of the limit can be undone.
pub fn invalid_embedded_fold(c: &Construction, id: Id) -> bool {
    if c.kind(id) != Kind::Function || c.value(id).is_defined() {
        return false;
    }
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let e = entry(c, d);
    let ctx = eval::Ctx::<false>::new(c, e, &eval::Env::None);
    e.nodes.iter().enumerate().any(|(i, node)| {
        matches!(*node, Node::ListOp(ListOp::Sum | ListOp::Product, list, count)
            if i != e.root as usize &&
            e.tys[list as usize] == Ty::List(Elem::Function) &&
            ctx.function_fold_terms(list, count).is_none())
    }) || e.parents.iter().any(|&parent| {
        // The list parser may already have turned the nested fold
        // into a function object. A named fold has the same behaviour.
        c.kind(parent) == Kind::Function && is_list_fold(c, parent) && !c.value(parent).is_defined()
    })
}

/// Lower a mixed literal to a hidden list before parsing the fold.
/// The named and anonymous forms then share the same type checks,
/// including for a numeric limit. Element still sees the scalar slots.
fn mixed_function_fold(c: &mut Construction, name: &str, rhs: &str) -> Option<Id> {
    if !rhs.starts_with("Sum") && !rhs.starts_with("Product") {
        return None;
    }
    let (command @ ("Sum" | "Product"), args) = crate::script::split_call(rhs)? else {
        return None;
    };
    if c.id(command).is_some() || !matches!(args.len(), 1 | 2) {
        return None;
    }
    if args[0].starts_with('{') {
        if !expression_names(args[0])
            .iter()
            .any(|&item| item == "x" || c.id(item).is_some_and(|id| c.kind(id) == Kind::Function))
        {
            return None;
        }
    } else {
        let (nested, input) = crate::script::split_call(args[0])?;
        match nested {
            "If" => {}
            "First" | "Last" | "Reverse" if mixed_function_items(c, c.id(input.first()?)?) => {}
            _ => return None,
        }
    }
    let start = c.checkpoint();
    let label = function_fold_list(c, args[0], false)?;
    let call = match args.get(1) {
        Some(limit) => format!("{command}({label}, {limit})"),
        None => format!("{command}({label})"),
    };
    match define_object(c, name, &call, None) {
        Ok(id) => {
            c.remember_construction_source(id, rhs);
            Some(id)
        }
        Err(_) => {
            c.discard_since(start);
            None
        }
    }
}

/// Keep the class and value of each member while the fold treats
/// numeric members as constant functions.
pub(crate) fn function_fold_list(
    c: &mut Construction,
    input: &str,
    lowered: bool,
) -> Option<String> {
    let start = c.checkpoint();
    let label = format!("\0arg{}", c.len());
    // A slice of a mixed list can contain only functions at creation.
    // It still needs a list object for the later changes of its length.
    if !define_object(c, &label, input, None).is_ok_and(|id| {
        if !lowered && input.starts_with('{') {
            mixed_function_items(c, id)
        } else {
            foldable_functions(c, id)
        }
    }) {
        c.discard_since(start);
        return None;
    }
    Some(label)
}

/// `{x, 2x, ...}`: a list of functions of `x`. GeoGebra makes each element
/// a function of its own (`GeoList` of `GeoFunction`); here each one is a
/// hidden function, and the list holds them as it holds `{f, g}`.
fn function_list(c: &mut Construction, name: &str, rhs: &str) -> Option<Result<Id, String>> {
    use lex::Tok;
    let tokens = lex::tokens(rhs).ok()?;
    if tokens.first()?.tok != Tok::LBrace || tokens.last()?.tok != Tok::RBrace {
        return None;
    }
    let mut depth = 0usize;
    let mut cuts = vec![tokens[0].end];
    for (k, token) in tokens.iter().enumerate() {
        match token.tok {
            Tok::LParen | Tok::LBrace => depth += 1,
            Tok::RParen | Tok::RBrace => {
                depth = depth.saturating_sub(1);
                // the brace of the first token closes before the end
                if depth == 0 && k + 1 != tokens.len() {
                    return None;
                }
            }
            Tok::Comma if depth == 1 => cuts.push(token.end),
            _ => {}
        }
    }
    let end = tokens.last()?.start;
    let mut elements = Vec::with_capacity(cuts.len());
    for (k, &from) in cuts.iter().enumerate() {
        let to = cuts.get(k + 1).map_or(end, |&next| next - 1);
        elements.push(rhs.get(from..to)?);
    }
    enum Item {
        Object(Id),
        Scalar(parse::Parsed),
        Expression(parse::Parsed),
        /// An expression in `x` and `y`: a function of both
        /// (`processFunctionNVar`).
        TwoVariables(parse::Parsed),
    }
    let mut items = Vec::with_capacity(elements.len());
    for text in elements {
        let parsed = parse::parse(c, text)
            .or_else(|_| parse::parse_equation(c, text))
            .ok()?;
        let number = matches!(parsed.tys[parsed.root as usize], Ty::Num(_));
        items.push(match parsed.nodes[parsed.root as usize] {
            Node::FunctionObject(id) if c.kind(id) == Kind::Function => Item::Object(id),
            Node::FunctionObject(id) if c.kind(id) == Kind::FunctionNVar => Item::Object(id),
            _ if parsed.uses_var && parsed.uses_y && number => Item::TwoVariables(parsed),
            _ if parsed.uses_var && number => Item::Expression(parsed),
            _ if number && !parsed.uses_y => Item::Scalar(parsed),
            _ => return None,
        });
    }
    if !items
        .iter()
        .any(|item| matches!(item, Item::Expression(_) | Item::TwoVariables(_)))
    {
        return None;
    }
    let start = c.checkpoint();
    let result = (|| {
        let mut roots = Vec::with_capacity(items.len());
        let mut nodes = Vec::new();
        let mut lits = Vec::new();
        for item in items {
            let id = match item {
                Item::Scalar(parsed) => {
                    // A mixed list keeps scalar members as scalars. In
                    // particular, {x, 2} has no constant function at 2.
                    let offset = nodes.len() as u32;
                    roots.push(offset + parsed.root);
                    for mut node in parsed.nodes {
                        map_children(&mut node, |k| offset + k);
                        nodes.push(node);
                    }
                    lits.extend(parsed.lits);
                    continue;
                }
                Item::Object(id) => id,
                Item::Expression(parsed) => {
                    let label = format!("\0function{}", c.len());
                    function(c, &label, parsed, false)?
                }
                Item::TwoVariables(parsed) => {
                    let label = format!("\0function{}", c.len());
                    two_variable_function(c, &label, parsed)?
                }
            };
            roots.push(nodes.len() as u32);
            nodes.push(Node::FunctionObject(id));
            lits.push(Lit::default());
        }
        finish_function_list(c, name, nodes, lits, roots)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

fn list_of_functions(c: &mut Construction, name: &str, ids: Vec<Id>) -> Result<Id, String> {
    let count = ids.len();
    let nodes = ids.into_iter().map(Node::FunctionObject).collect();
    finish_function_list(
        c,
        name,
        nodes,
        vec![Lit::default(); count],
        (0..count as u32).collect(),
    )
}

fn finish_function_list(
    c: &mut Construction,
    name: &str,
    mut nodes: Vec<Node>,
    mut lits: Vec<Lit>,
    roots: Vec<u32>,
) -> Result<Id, String> {
    let count = roots.len() as u32;
    let start = nodes.len() as u32;
    nodes.extend(roots.into_iter().map(Node::Item));
    nodes.push(Node::List(start, count));
    lits.resize(nodes.len(), Lit::default());
    let root = nodes.len() as u32 - 1;
    let parsed = reparse(c, Kind::List, &nodes, &lits, root).ok_or("cannot list the functions")?;
    add(c, name, parsed, Kind::List)
}

/// `Element({x, 2x}, n)`: give the literal a hidden list of functions, so the
/// command can copy a function just as it does from a named list.
fn element_function_list(c: &mut Construction, rhs: &str) -> Option<String> {
    use lex::Tok;
    if !rhs.trim_start().starts_with("Element") {
        return None;
    }
    let tokens = lex::tokens_with_square_calls(rhs, true).ok()?;
    let [command, open, first, rest @ ..] = tokens.as_slice() else {
        return None;
    };
    if !matches!(&command.tok, Tok::Name { text, call: true } if text == "Element")
        || open.tok != Tok::LParen
        || first.tok != Tok::LBrace
    {
        return None;
    }
    let mut depth = 1;
    for token in rest {
        match token.tok {
            Tok::LBrace => depth += 1,
            Tok::RBrace => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            let label = format!("\0list{}", c.len());
            function_list(c, &label, &rhs[first.start..token.end])?.ok()?;
            return Some(format!(
                "{}{label}{}",
                &rhs[..first.start],
                &rhs[token.end..]
            ));
        }
    }
    None
}

/// A symbolic predicate reads the function object produced by its inline
/// command, including an undefined element of a list of functions.
fn factored_list_element(c: &mut Construction, rhs: &str) -> Option<String> {
    if !rhs.starts_with("IsFactored") {
        return None;
    }
    let (command, args) = crate::script::split_call(rhs)?;
    let ("IsFactored", [arg]) = (command, args.as_slice()) else {
        return None;
    };
    let start = c.checkpoint();
    let label = format!("\0element{}", c.len());
    let text = element_function_list(c, arg)?;
    match define_object(c, &label, &text, None) {
        Ok(id) if c.kind(id) == Kind::Function => Some(format!("{command}({label})")),
        _ => {
            c.discard_since(start);
            None
        }
    }
}

/// The hidden label of the derivative `f'` of a function `f`.
pub(crate) fn derivative_label(name: &str) -> String {
    format!("\0{name}")
}

/// `f'` and `f''` that name no object are derivatives of the function `f`
/// (the parser's `<DERIVATIVE>` after a label, `Operation.DERIVATIVE`):
/// each becomes a hidden `Derivative` of the one with a prime less, which
/// the parser reads for the name. Answers whether one was made.
pub(crate) fn derivative_helpers(c: &mut Construction, text: &str) -> Result<bool, String> {
    use crate::algo::calculus::{CalculusDef, DerivativeMode};
    let Ok(tokens) = lex::tokens(text) else {
        return Ok(false);
    };
    let mut made = false;
    for token in tokens {
        let lex::Tok::Name { text: name, .. } = token.tok else {
            continue;
        };
        if !name.ends_with('\'') || c.id(&name).is_some() {
            continue;
        }
        let base = name.trim_end_matches('\'');
        let Some(f) = c.id(base) else {
            continue;
        };
        // a conic `y = f(x)` is the function of its right side
        // (`GeoConic.getFunction`, `GeoLine.definitionAsFunction`)
        match c.kind(f) {
            Kind::Function => (),
            Kind::Conic if equation::conic_function_entry(c, f).is_some() => (),
            _ => continue,
        }
        // one prime at a time: `f''` is the derivative of `f'`
        for primes in 1..=name.len() - base.len() {
            let label = derivative_label(&name[..base.len() + primes]);
            if c.id(&label).is_some() {
                continue;
            }
            let previous = &name[..base.len() + primes - 1];
            let function = if primes == 1 {
                f
            } else {
                c.id(&derivative_label(previous))
                    .ok_or("no function to differentiate")?
            };
            let def = CalculusDef::Derivative {
                function: function.0 as u32,
                order: None,
                // Operation.DERIVATIVE asks for the fast derivative.
                mode: DerivativeMode::Prime,
            };
            c.add(&label, Def::Calculus(def))
                .map_err(|e| e.to_string())?;
            made = true;
        }
    }
    Ok(made)
}

fn names_x(text: &str) -> bool {
    text.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .any(|name| name == "x")
}

/// The text with the variable `x` named `name`.
pub(crate) fn rename_x(text: &str, name: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut last = None;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let whole = !last.is_some_and(word) && !chars.peek().copied().is_some_and(word);
        if ch == 'x' && whole {
            out.push_str(name);
        } else {
            out.push(ch);
        }
        last = Some(ch);
    }
    out
}

/// The first function the tree reads at its own variable.
fn read_function(nodes: &[Node]) -> Option<Id> {
    nodes.iter().find_map(|node| match *node {
        Node::Apply(f, argument) => matches!(nodes[argument as usize], Node::Var).then_some(f),
        // the argument of a CAS command (`Expand(f)`)
        Node::FunctionObject(f) => Some(f),
        _ => None,
    })
}

/// Names the variable of the function `id`.
fn set_variable(c: &mut Construction, id: Id, variable: Option<Variable>) {
    if let Def::Expr(def) = c.def(id) {
        c.exprs.entries[def.index as usize].variable = variable;
        if entry(c, def).expands_body {
            refresh_expanded_body(c, def);
        }
    }
}

/// The function whose value is the one of `outer` at the expression `rhs`.
pub(crate) fn define_function_at(
    c: &mut Construction,
    name: &str,
    outer: Id,
    rhs: &str,
) -> Result<Id, String> {
    let mut parsed = parse::parse_function(c, rhs)?;
    parsed.nodes.push(Node::Apply(outer, parsed.root));
    parsed.lits.push(Lit::default());
    let root = parsed.nodes.len() - 1;
    let (tys, depth, cost, vars) = types::check(c, &parsed.nodes, root as u32)?;
    if depth[root] > parse::MAX_DEPTH {
        return Err("the expression is nested too deeply".into());
    }
    if cost[root] > parse::MAX_COST {
        return Err("the expression is too large to evaluate".into());
    }
    parsed.root = root as u32;
    (parsed.depth, parsed.cost, parsed.vars) = (depth[root], cost[root], vars[root]);
    parsed.tys = tys;
    for reads in [&mut parsed.parents, &mut parsed.inputs] {
        if !reads.contains(&outer) {
            reads.push(outer);
        }
    }
    function(c, name, parsed, false)
}

pub(crate) fn define_slow_plot(
    c: &mut Construction,
    name: &str,
    source: Id,
    slider: Id,
    corners: [Id; 2],
) -> Result<Id, String> {
    let mut b = equation::Builder::empty();
    let [left, right] = corners.map(|id| {
        let corner = b.push(Node::Obj(id));
        b.push(Node::Un(Un::X, corner))
    });
    let width = b.push(Node::Bin(Bin::Sub, right, left));
    let fraction = b.push(Node::Obj(slider));
    let extent = b.push(Node::Bin(Bin::Mul, fraction, width));
    let cutoff = b.push(Node::Bin(Bin::Add, left, extent));
    let x = b.push(Node::Var);
    let condition = b.push(Node::Bin(Bin::Less, x, cutoff));
    let value = b.push(Node::Apply(source, x));
    let root = b.push(Node::If(IfMode::List, condition, value, NONE));
    function(c, name, b.finish(c, root)?, false)
}

pub(crate) fn define_system_function(
    c: &mut Construction,
    label: &str,
    rhs: &str,
    parameters: &[&str],
) -> Result<Id, String> {
    // Keep the integrand as an unlabelled function so live coefficients
    // rebuild the primitive and the XML template can show the original call.
    let mut integral = None;
    let mut body = rhs;
    if let Some(("NIntegral", args)) = crate::script::split_call(rhs) {
        if let [integrand, variable] = args.as_slice() {
            let parameter = parameters
                .iter()
                .position(|name| name == variable)
                .ok_or("NIntegral needs a declared function parameter")?;
            integral = Some((format!("\0arg{}", c.len()), parameter as u32));
            body = integrand;
        }
    }
    let parsed = parse::parse_system(c, body, parameters)?;
    if integral.is_some() && !matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) {
        return Err("NIntegral needs a numeric function".into());
    }
    let name = integral
        .as_ref()
        .map_or(label, |(hidden, _)| hidden.as_str());
    let id = add(c, name, parsed, Kind::FunctionNVar)?;
    if parameters != ["x", "y"] {
        let names = parameters.join(", ").into();
        set_variable(c, id, Some(Variable::Named(names)));
    }
    if let Some((_, parameter)) = integral {
        let def = crate::algo::calculus::CalculusDef::PartialIntegral {
            function: id.index() as u32,
            parameter,
        };
        return c.add(label, Def::Calculus(def)).map_err(|e| e.to_string());
    }
    Ok(id)
}

pub(crate) fn define_parametric_coordinate(
    c: &mut Construction,
    label: &str,
    rhs: &str,
    parameter: &str,
) -> Result<Id, String> {
    let parsed = parse::parse_parameter(c, rhs, parameter)?;
    if parsed
        .nodes
        .iter()
        .any(|node| matches!(node, Node::Cas(op, ..) if op.is_rewrite()))
    {
        // CmdCurveCartesian checks for GeoNumberValue after resolving the
        // local parameter. These commands return a function.
        return Err("`Curve` needs numeric coordinates".into());
    }
    coordinate_function(c, label, parsed, parameter)
}

/// A coordinate of a curve, whose parameter the entry has from the start:
/// whether it is defined depends on that.
fn coordinate_function(
    c: &mut Construction,
    label: &str,
    parsed: parse::Parsed,
    parameter: &str,
) -> Result<Id, String> {
    numeric_only(&parsed)?;
    let parsed = function_tree(c, parsed, false)?;
    let mut entry = Entry::new(c, parsed, true);
    entry.curve_parameter = Some(parameter.into());
    add_entry(
        c,
        label,
        entry,
        Kind::Function,
        AngleStyle::Unbounded,
        false,
    )
    .map_err(|e| e.to_string())
}

pub(crate) use commands::text::{expand_function_calls, parameter_expression};

pub(crate) fn set_function_parameter_name(c: &mut Construction, id: Id, name: &str) {
    let Def::Expr(def) = c.def(id) else {
        unreachable!("a named parameter belongs to a function expression");
    };
    c.exprs.entries[def.index as usize].curve_parameter = Some(name.into());
}

/// Legacy Function stores the graph's bounds separately. Parse the bounds
/// with the body to retain all of their construction dependencies.
pub(crate) fn define_function_interval(
    c: &mut Construction,
    label: &str,
    restriction: &str,
    parameter: &str,
) -> Result<Id, String> {
    let parsed = parse::parse_parameter(c, restriction, parameter)?;
    let Node::If(_, condition, body, _) = parsed.nodes[parsed.root as usize] else {
        return Err("expected a function interval".into());
    };
    let Node::Bin(Bin::And, left, right) = parsed.nodes[condition as usize] else {
        return Err("expected two function bounds".into());
    };
    let (Node::Bin(Bin::LessEqual, min, _), Node::Bin(Bin::LessEqual, _, max)) =
        (parsed.nodes[left as usize], parsed.nodes[right as usize])
    else {
        return Err("expected two inclusive function bounds".into());
    };
    if !matches!(parsed.tys[body as usize], Ty::Num(_)) || reads_list(&parsed.nodes, &parsed.tys) {
        return Err("expected a numeric function on the interval".into());
    }
    let mut e = Entry::new(c, parsed, true);
    e.root = body;
    e.interval = Some(FunctionInterval {
        bounds: [min, max],
        range: None,
        defined: false,
    });
    e.interval = e.evaluate_interval(c);
    e.curve_parameter = Some(parameter.into());
    add_entry(c, label, e, Kind::Function, AngleStyle::Unbounded, false).map_err(|e| e.to_string())
}

/// Only dependent bounds can change representation. Cache that fact
/// once when the entry is built, so moving a parent or reading several
/// points on one graph never scans its expression per point.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GraphGuard {
    Static,
    /// Function(expression, min, max) keeps its direct variable until read.
    Interval,
    /// A dependent comparison initially or after expansion in place.
    Simple,
    /// A parent edit or the XML reader wrapped the variable again.
    Wrapped,
}

impl GraphGuard {
    fn new(e: &Entry) -> Self {
        let Node::If(_, guard, _, NONE) = e.nodes[e.root as usize] else {
            return Self::Static;
        };
        let compared = matches!(
            e.nodes[guard as usize],
            Node::Bin(
                Bin::Less | Bin::LessEqual | Bin::Greater | Bin::GreaterEqual,
                _,
                _
            )
        ) || matches!(e.lits[guard as usize], Lit::Chain);
        if !compared {
            return Self::Static;
        }
        let nodes = &e.nodes[..=guard as usize];
        charge(nodes.len() as u64);
        if !nodes.iter().any(|node| matches!(node, Node::Obj(_))) {
            Self::Static
        } else if e.curve_parameter.is_some() {
            Self::Interval
        } else {
            Self::Simple
        }
    }
}

/// CmdIf wraps conditions that read a construction object. The first
/// projection tests the wrapped variable before expandToPolyFunction
/// simplifies it. That change is shared by all points on the graph.
pub(crate) fn simplify_guard(c: &mut Construction, id: Id) -> bool {
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let guard = &mut c.exprs.entries[d.index as usize].guard;
    if *guard != GraphGuard::Wrapped {
        return false;
    }
    *guard = GraphGuard::Simple;
    true
}

pub(crate) fn restore_guard(c: &mut Construction, id: Id) -> bool {
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let e = &mut c.exprs.entries[d.index as usize];
    if e.guard == GraphGuard::Static {
        return false;
    }
    e.guard = GraphGuard::Wrapped;
    true
}

pub(crate) fn conditional_graph(c: &Construction, id: Id) -> bool {
    function_object_entry(c, id)
        .is_some_and(|e| matches!(e.nodes[e.root as usize], Node::If(_, _, _, NONE)))
}

/// GeoFunction.pointChanged clamps the parameter of a one-branch If.
/// A chained comparison uses GeoIntervalUtil without a margin, whereas
/// a single strict comparison offsets only the side tested by Desktop.
pub(crate) fn graph_coordinate(c: &Construction, id: Id, x: f64) -> f64 {
    fn bound(c: &Construction, e: &Entry, i: u32) -> Option<(bool, bool, f64)> {
        let Node::Bin(op, a, b) = e.nodes[i as usize] else {
            return None;
        };
        let (small, large) = match op {
            Bin::Less | Bin::LessEqual => (a, b),
            Bin::Greater | Bin::GreaterEqual => (b, a),
            _ => return None,
        };
        let (lower, n) = match (e.nodes[small as usize], e.nodes[large as usize]) {
            (Node::Var, _) => (false, large),
            (_, Node::Var) => (true, small),
            _ => return None,
        };
        if derivative::reads_variable(e, n, parse::MAX_DEPTH) {
            return None;
        }
        let value = sample_subtree(c, e, n, f64::NAN);
        (!value.is_nan()).then_some((lower, matches!(op, Bin::Less | Bin::Greater), value))
    }

    let Some(e) = function_object_entry(c, id) else {
        return x;
    };
    if e.guard == GraphGuard::Wrapped {
        return x;
    }
    let Node::If(_, condition, _, NONE) = e.nodes[e.root as usize] else {
        return x;
    };
    if matches!(e.lits[condition as usize], Lit::Chain) {
        let Node::Bin(Bin::And, left, right) = e.nodes[condition as usize] else {
            return x;
        };
        let mut min = f64::NEG_INFINITY;
        let mut max = f64::INFINITY;
        for i in [left, right] {
            match bound(c, e, i) {
                Some((true, _, v)) => min = min.max(v),
                Some((false, _, v)) => max = max.min(v),
                None => return x,
            }
        }
        return if min <= max { x.clamp(min, max) } else { x };
    }
    let Some((lower, strict, limit)) = bound(c, e, condition) else {
        return x;
    };
    let epsilon = if strict {
        crate::tol::MIN_PRECISION
    } else {
        0.0
    };
    if lower && x < limit {
        limit + epsilon
    } else if !lower && x >= limit {
        limit - epsilon
    } else {
        x
    }
}

/// A legacy function exposes its saved graph interval even while undefined.
pub(crate) fn function_interval(c: &Construction, id: Id) -> Option<Option<[f64; 2]>> {
    let Def::Expr(def) = c.def(id) else {
        return None;
    };
    Some(entry(c, def).interval?.range)
}

/// Whether the slope expression `text` reads `x` and whether it reads
/// `y`; `None` when it does not parse. The symbolic `SolveODE` forms
/// refuse a slope that reads neither (a number).
pub fn slope_variables(c: &Construction, text: &str) -> Option<(bool, bool)> {
    let parsed = parse::parse_equation(c, text).ok()?;
    Some((parsed.uses_var, parsed.uses_y))
}

/// Hidden two-variable function for a slope field or integral curve.
pub(crate) fn define_slope(c: &mut Construction, label: &str, rhs: &str) -> Result<Id, String> {
    let reads_nvar = expression_names(rhs).into_iter().any(|name| {
        c.id(name)
            .is_some_and(|id| c.kind(id) == Kind::FunctionNVar)
    });
    if !reads_nvar {
        return numeric_function(c, label, parse::parse_equation(c, rhs)?);
    }
    // Arithmetic on a named function of two variables uses both of its
    // coordinates when the result is passed as a slope.
    let parsed = parse::parse_system(c, rhs, &["x", "y"])?;
    if !matches!(parsed.tys[parsed.root as usize], Ty::Num(_)) {
        return Err("a slope must give a number".into());
    }
    add(c, label, parsed, Kind::FunctionNVar)
}

pub(crate) fn define_function_of_y(
    c: &mut Construction,
    label: &str,
    rhs: &str,
) -> Result<Id, String> {
    add(
        c,
        label,
        parse::parse_parameter(c, rhs, "y")?,
        Kind::Function,
    )
}

fn numeric_function(c: &mut Construction, name: &str, parsed: parse::Parsed) -> Result<Id, String> {
    numeric_only(&parsed)?;
    function(c, name, parsed, false)
}

fn numeric_only(parsed: &parse::Parsed) -> Result<(), String> {
    if parsed.tys[parsed.root as usize] == Ty::Bool {
        return Err("a function that gives a boolean is not supported here".into());
    }
    Ok(())
}

fn function(
    c: &mut Construction,
    name: &str,
    parsed: parse::Parsed,
    of_y: bool,
) -> Result<Id, String> {
    let parsed = function_tree(c, parsed, of_y)?;
    add_parsed(c, name, parsed, Kind::Function, AngleStyle::Unbounded, of_y)
        .map_err(|e| e.to_string())
}

/// The tree a function keeps, checked.
fn function_tree(
    c: &Construction,
    parsed: parse::Parsed,
    of_y: bool,
) -> Result<parse::Parsed, String> {
    match parsed.root_operand(c) {
        Ty::Vec | Ty::Complex | Ty::Object | Ty::Function | Ty::Text => {
            return Err("a function must give a number or a boolean".into());
        }
        Ty::List(_) => return Err("a function cannot give a list".into()),
        Ty::Num(_) if of_y => return Err("a function of y must give a boolean".into()),
        Ty::Num(_) | Ty::Bool => {}
    }
    let root = parsed.root as usize;
    if parsed
        .nodes
        .iter()
        .enumerate()
        .any(|(i, node)| i != root && matches!(node, Node::PolynomialPart(..)))
    {
        return Err(
            "name the polynomial division result before using it in another function".into(),
        );
    }
    if scalar_function_body(&parsed.nodes, &parsed.tys) {
        Ok(parsed)
    } else {
        sequence_product::expand(c, &parsed)
            .ok_or_else(|| "a list in a function is not supported".to_owned())
    }
}

fn add(c: &mut Construction, name: &str, parsed: parse::Parsed, kind: Kind) -> Result<Id, String> {
    add_parsed(c, name, parsed, kind, AngleStyle::Unbounded, false).map_err(|e| e.to_string())
}

/// A hidden function object of the inline expression `text`, the argument
/// of a command that reads a function (`sin(x)` in `Polynomial(sin(x))`;
/// see `script::resolve_geometry_arguments`).
/// The tree of `text` over the construction, without adding an object
/// (`ParseToFunction`).
pub(crate) fn parse_text(c: &Construction, text: &str) -> Option<Parsed> {
    parse::parse(c, text).ok()
}

/// A copy of the function tree `e` that reads the numbers among `fixed` as
/// the values they hold now, as `AlgoSequence` copies its expression for
/// every value of the variable; `None` when the tree reads one of `fixed`
/// in another way or one that is no number.
pub(crate) fn frozen_function(c: &Construction, e: &Entry, fixed: &[Id]) -> Option<Entry> {
    if !e.parents.iter().any(|p| fixed.contains(p)) {
        return Some(e.clone());
    }
    let mut copy = e.clone();
    for node in &mut copy.nodes {
        charge(1);
        match *node {
            Node::Obj(id) if fixed.contains(&id) => match c.value(id) {
                Value::Number(v) => *node = Node::Num(v),
                _ => return None,
            },
            Node::ItemObject(id)
            | Node::FunctionObject(id)
            | Node::Apply(id, _)
            | Node::Apply2(id, ..)
            | Node::ApplyN(id, ..)
            | Node::Side(id, _)
            | Node::ObjectDefined(id)
            | Node::IntervalBound(_, id)
                if fixed.contains(&id) =>
            {
                return None
            }
            Node::Cmd(def, _) if def.parents().as_slice().iter().any(|p| fixed.contains(p)) => {
                return None
            }
            _ => {}
        }
    }
    copy.parents.retain(|p| !fixed.contains(p));
    Some(copy)
}

/// The value of the function tree `e` at `x`, a copy a list holds.
pub(crate) fn sample_entry(c: &Construction, e: &Entry, x: f64) -> f64 {
    eval::sample(c, e, x)
}

/// The tree of `text` as a function of the variables `names`
/// (`evaluateToFunctionNVar`); `None` when it is no such function.
pub(crate) fn parse_nvar_text(c: &Construction, text: &str, names: &[&str]) -> Option<Parsed> {
    parse::parse_system(c, text, names).ok()
}

/// The entry of a function of the variables `names`, as
/// `define_system_function` keeps it.
pub(crate) fn function_nvar_entry(c: &Construction, parsed: Parsed, names: &[&str]) -> Entry {
    let mut entry = Entry::new(c, parsed, true);
    if names != ["x", "y"] {
        entry.variable = Some(Variable::Named(names.join(", ").into()));
    }
    entry
}

pub(crate) fn argument_function(c: &mut Construction, text: &str, label: &str) -> Option<Id> {
    let parsed = parse::parse(c, text).ok()?;
    match parsed.tys[parsed.root as usize] {
        Ty::Num(_) if parsed.uses_var => add(c, label, parsed, Kind::Function).ok(),
        _ => None,
    }
}

/// Treat a numeric argument to CmdIntegral as a constant function,
/// keeping its dependencies on existing objects.
pub(crate) fn constant_function(c: &mut Construction, text: &str, label: &str) -> Option<Id> {
    let parsed = parse::parse(c, text).ok()?;
    match parsed.tys[parsed.root as usize] {
        Ty::Num(_) if !parsed.uses_var => add(c, label, parsed, Kind::Function).ok(),
        _ => None,
    }
}

fn add_parsed(
    c: &mut Construction,
    name: &str,
    parsed: parse::Parsed,
    kind: Kind,
    angle_style: AngleStyle,
    function_of_y: bool,
) -> Result<Id, Error> {
    let function = kind == Kind::Function;
    // `AlgebraProcessor.processNumber`: independent unless it reads an
    // object; a command such as `Mod(7, 3)` makes a helper object, so an
    // expression with one is dependent even on constants.
    let has_command = parsed.nodes.iter().any(|n| {
        matches!(n, Node::Bin(op, ..) if op.is_command())
            || matches!(
                n,
                Node::Cmd(..) | Node::If(IfMode::Algo, ..) | Node::Vector(_) | Node::Cas(..)
            )
            || matches!(
                n,
                Node::Financial(..) | Node::Probability(..) | Node::Random(..)
            )
            || is_list_node(n)
    });
    // a constant boolean (`b = 1 < 2`) or list stays an expression: there
    // is no free boolean or list object
    let constant = parsed.parents.is_empty()
        && !function
        && !has_command
        && !matches!(
            kind,
            Kind::Boolean | Kind::List | Kind::Text | Kind::FunctionNVar
        );
    let vector_label = kind == Kind::Vector;
    let mut entry = Entry::new(c, parsed, function);
    entry.function_of_y = function_of_y;
    if constant {
        // `AlgebraProcessor`: an expression without objects is free.
        let angle = entry.root_ty() == Ty::Num(1);
        let (raw, dec) = eval::root(c, &entry, None);
        let free = match raw {
            Raw::Num(v) if v.is_finite() && angle => Some(Def::Angle(v)),
            Raw::Num(v) if v.is_finite() => Some(Def::Number(v)),
            Raw::Vec(x, y) if x.is_finite() && y.is_finite() => Some(if vector_label {
                Def::Vector(VectorDef::Free { x, y })
            } else {
                Def::FreePoint { x, y }
            }),
            // a complex number is a free point in the style `COORD_COMPLEX`
            Raw::Complex(x, y) if x.is_finite() && y.is_finite() => Some(Def::FreePoint { x, y }),
            Raw::List(_)
            | Raw::Num(_)
            | Raw::Vec(..)
            | Raw::Complex(..)
            | Raw::Homogeneous(_)
            | Raw::Curve(..) => None,
        };
        if let Some(def) = free {
            let number = matches!(kind, Kind::Number | Kind::Angle) && matches!(raw, Raw::Num(_));
            let fraction = number
                .then(|| fraction::tree_fraction(c, &entry, entry.root))
                .flatten();
            let id = c.add(name, def)?;
            match raw {
                // a complex number is a free point in the style `COORD_COMPLEX`
                Raw::Complex(..) => c.set_complex_style(id),
                // a polar pair, or arithmetic on one, keeps the style `COORD_POLAR`
                Raw::Vec(..) if polar_entry(c, &entry) => c.set_polar_style(id),
                _ => {}
            }
            if let (Some(d), true, Raw::Num(v)) = (dec, number, raw) {
                if let Some(d) = d.get(v) {
                    set_free_decimal(c, id, d.into_owned());
                }
            }
            set_free_fraction(c, id, fraction);
            return Ok(id);
        }
    }
    add_entry(c, name, entry, kind, angle_style, constant)
}

fn add_entry(
    c: &mut Construction,
    name: &str,
    mut entry: Entry,
    kind: Kind,
    angle_style: AngleStyle,
    independent: bool,
) -> Result<Id, Error> {
    let index = u32::try_from(c.exprs.entries.len()).map_err(|_| Error::UnknownObject)?;
    // AlgoIf and AlgoListElement copy existing points. Arithmetic point
    // expressions go through AlgoDependentPoint and reject infinity.
    let allows_infinite_point = independent
        || matches!(
            entry.nodes[entry.root as usize],
            Node::If(IfMode::Algo, ..)
                | Node::ListOp(
                    ListOp::Element(_) | ListOp::ObjectIndex(_) | ListOp::SelectedElement(_),
                    ..
                )
        );
    if kind == Kind::Function {
        entry.guard = GraphGuard::new(&entry);
    }
    if kind == Kind::Function
        && entry
            .nodes
            .iter()
            .any(|node| matches!(node, Node::ApplyN(..)))
    {
        entry.calls = initial_body_calls(c, &entry).map(|mut calls| {
            calls.revision = new_list_value_revision();
            std::sync::Arc::from(calls)
        });
        c.exprs.has_full_calls |= entry.calls.is_some();
    }
    c.exprs.entries.push(entry);
    c.exprs.pending = Some(index);
    let result = c.add(
        name,
        Def::Expr(ExprDef {
            kind,
            index,
            angle_style,
            allows_infinite_point,
        }),
    );
    c.exprs.pending = None;
    if let Ok(id) = &result {
        c.defined_coordinate_style(*id);
    } else {
        c.exprs.entries.pop();
    }
    result
}

#[cfg(test)]
mod tests;
