// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Derivative.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoFractionText.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Evaluate the rules of GeoGebra's `NoCASDerivativeCache` for tangent and
//! length. Read operand values through the ordinary evaluator and compute
//! gradients directly from the stored nodes, without expanding a derivative
//! tree. The budget includes operand evaluation and nested function calls.

use super::equation::Builder;
use super::eval::{fold_values, scalar, Ctx, Env, Lists, Local, Val};
use super::math;
use super::{children, Bin, CallOp, Elem, Entry, IfMode, ListOp, Node, Ty, Un, NONE};
use crate::kernel::{Construction, Id, Value};
use crate::tol::STANDARD_PRECISION;
use std::f64::consts::{LN_10, LN_2};

/// Pushes the tree of the distribution function node `i` of `b`
/// (`Normal(m, s, x)` and the others) with the current value of its flag,
/// and returns its root; `None` for any other node or a flag that is no
/// boolean.
pub(crate) fn distribution_tree(c: &Construction, b: &mut Builder, i: u32) -> Option<u32> {
    let Node::Probability(op, slots) = b.node(i) else {
        return None;
    };
    let cumulative = match slots[3] {
        NONE => true,
        flag => match b.node(flag) {
            Node::Bool(value) => value,
            Node::Obj(id) => match c.value(id) {
                Value::Bool(value) => value,
                _ => return None,
            },
            _ => return None,
        },
    };
    super::commands::probability::tree::function_tree(b, op, slots, cumulative)
}

pub(crate) struct FunctionDerivative<'a> {
    construction: &'a Construction,
    function: &'a Entry,
    budget: Lists,
}

impl<'a> FunctionDerivative<'a> {
    pub(crate) fn new(construction: &'a Construction, id: Id) -> Option<Self> {
        if construction.value(id) != Value::Function {
            return None;
        }
        Self::from_expression(construction, id)
    }

    pub(crate) fn for_curve_graph(construction: &'a Construction, id: Id) -> Option<Self> {
        if super::function_interval(construction, id).is_some() {
            return Self::from_expression(construction, id);
        }
        Self::new(construction, id)
    }

    fn from_expression(construction: &'a Construction, id: Id) -> Option<Self> {
        Some(Self {
            construction,
            function: super::function_object_entry(construction, id)?,
            budget: Lists::new(Vec::new()),
        })
    }

    pub(crate) fn value(&self, x: f64) -> f64 {
        let env = Env::Value(x);
        self.context(self.function, &env).fast(self.function.root)
    }

    pub(crate) fn slope(&self, x: f64) -> f64 {
        gradient_at(
            self.construction,
            self.function,
            x,
            &self.budget,
            super::MAX_DEPTH,
        )
        .unwrap_or(f64::NAN)
    }

    fn context<'b>(&'b self, e: &'b Entry, env: &'b Env<'b, true>) -> Ctx<'b, true> {
        Ctx {
            meter: Some(&self.budget),
            ..Ctx::new(self.construction, e, env)
        }
    }

    /// Whether the function's expression is a lone leaf `MyDouble` of zero:
    /// a literal number by itself, as in `f(x) = 0`.
    pub(crate) fn literal_zero(&self) -> Option<f64> {
        literal_zero(self.function, self.function.root)
    }

    /// Whether the expression reads its variable (`containsDeep`).
    pub(crate) fn reads_variable(&self) -> bool {
        reads_variable(self.function, self.function.root, super::parse::MAX_DEPTH)
    }

    /// Whether the tree `Derivative.get` builds for the expression is a leaf
    /// `MyDouble` of zero, with its sign.
    pub(crate) fn derivative_leaf_zero(&self) -> Option<f64> {
        derivative_leaf_zero(
            self.construction,
            self.function,
            self.function.root,
            super::parse::MAX_DEPTH,
        )
    }
}

/// The tangent slope of a defined function, including an affine image.
pub(crate) fn function_slope(c: &Construction, id: Id, x: f64) -> Option<f64> {
    let budget = Lists::new(Vec::new());
    applied_slope(c, id, x, &budget, super::MAX_DEPTH)
}

fn applied_slope(c: &Construction, id: Id, x: f64, budget: &Lists, depth: u32) -> Option<f64> {
    if c.value(id) != Value::Function {
        return None;
    }
    if let Some(e) = super::eval::function_entry(c, id) {
        return gradient_at(c, e, x, budget, depth);
    }
    let image = super::element_slot(c, id)?.image()?;
    if !budget.charge(image.transforms().count() as u64 + 1) {
        return None;
    }
    // Both axes scale by the same factor under each transformation
    // that keeps a function a function, so the slope is unchanged.
    let argument = crate::algo::curve::image_function_argument(image, x)?;
    applied_slope(c, image.source, argument, budget, depth.checked_sub(1)?)
}

fn gradient_at(c: &Construction, e: &Entry, x: f64, budget: &Lists, depth: u32) -> Option<f64> {
    let env = Env::Value(x);
    Walker {
        ctx: Ctx {
            meter: Some(budget),
            ..Ctx::new(c, e, &env)
        },
        x,
        budget,
    }
    .gradient(e.root, depth)
}

/// A lone leaf `MyDouble` of zero.
pub(crate) fn literal_zero(entry: &Entry, root: u32) -> Option<f64> {
    match entry.nodes[root as usize] {
        Node::Num(v) if v == 0.0 => Some(v),
        _ => None,
    }
}

/// Whether the subtree reads the function variable or the variable of a
/// `Sequence` around it (`containsDeep`), without a work meter.
pub(super) fn reads_variable(entry: &Entry, i: u32, depth: u32) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return true;
    };
    match entry.nodes[i as usize] {
        Node::Var | Node::VarY | Node::Local(..) => true,
        node => children(&node).any(|child| reads_variable(entry, child, depth)),
    }
}

/// A lone `MyDouble` of the subtree.
fn literal(entry: &Entry, i: u32) -> Option<f64> {
    match entry.nodes[i as usize] {
        Node::Num(v) => Some(v),
        _ => None,
    }
}

/// `isNumberValue` and `!containsDeep(fv)`: a numeric subtree that reads
/// no variable.
fn constant(entry: &Entry, i: u32, depth: u32) -> bool {
    matches!(entry.tys[i as usize], Ty::Num(_)) && !reads_variable(entry, i, depth)
}

/// `this.multiply(v2)` with `v2` a constant factor: a literal zero factor
/// takes the place of the product with its sign; otherwise the product is a
/// leaf exactly when `this`, the derivative of the other factor, is one.
fn multiplied(derivative: Option<f64>, factor: Option<f64>) -> Option<f64> {
    match factor {
        Some(v) if v == 0.0 => Some(v),
        _ => derivative,
    }
}

/// `wrap(left).multiply(right')` of the product rule: the derivative of the
/// right factor, or the literal zero on the left.
fn product(left: Option<f64>, derivative: Option<f64>) -> Option<f64> {
    derivative.or(left.filter(|v| *v == 0.0))
}

/// `left'.plus(right')`: the sum is a leaf exactly when the right addend is
/// a zero leaf that is left out.
fn added(left: Option<f64>, right: Option<f64>) -> Option<f64> {
    right.is_some().then_some(left).flatten()
}

/// Whether the tree `Derivative.get` builds for the subtree is a leaf
/// `MyDouble` of zero, with its sign. `None` for every other tree, including
/// the ones these rules do not follow.
fn derivative_leaf_zero(c: &Construction, e: &Entry, i: u32, depth: u32) -> Option<f64> {
    let depth = depth.checked_sub(1)?;
    let zero = Some(0.0);
    let rec = |i| derivative_leaf_zero(c, e, i, depth);
    match e.nodes[i as usize] {
        // a MyDouble leaf and a GeoElement leaf differentiate to the leaf 0
        Node::Num(_)
        | Node::MinusOne
        | Node::Degree
        | Node::AngleLiteral(_)
        | Node::Obj(_)
        | Node::VarY => zero,
        Node::Un(Un::FractionalPart, arg) => rec(arg),
        // `new ExpressionNode(kernel, 0)`
        Node::Un(Un::Floor | Un::Ceil | Un::Round, _)
        | Node::Bin(
            Bin::Round2
            | Bin::FoldCount
            | Bin::Less
            | Bin::Greater
            | Bin::LessEqual
            | Bin::GreaterEqual,
            _,
            _,
        ) => zero,
        // `node(left).multiply(left')` without a later factor or divisor
        // keeps a zero leaf of the argument
        Node::Un(
            Un::Sin | Un::Tan | Un::Sec | Un::Sinh | Un::Cosh | Un::Tanh | Un::Exp | Un::Gamma,
            arg,
        ) => rec(arg),
        // `f'(arg) * arg'`
        Node::Apply(f, arg) if c.kind(f) == crate::Kind::Function => rec(arg),
        // a constant factor comes out, GeoGebra's right one first
        Node::Bin(Bin::Mul, a, b) if constant(e, b, depth) => multiplied(rec(a), literal(e, b)),
        Node::Bin(Bin::Mul, a, b) if constant(e, a, depth) => multiplied(rec(b), literal(e, a)),
        // `left.multiply(right').plus(right.multiply(left'))`
        Node::Bin(Bin::Mul, a, b) => added(
            product(literal(e, a), rec(b)),
            product(literal(e, b), rec(a)),
        ),
        Node::Bin(Bin::Add, a, b) => added(rec(a), rec(b)),
        // `left'.subtract(right')`: a zero right side leaves the left one,
        // and a zero left one gives way to a negated tree
        Node::Bin(Bin::Sub, a, b) => rec(b).is_some().then_some(rec(a)).flatten(),
        // `left'.divideSimplify(right)` by a constant divisor: a zero leaf
        // stays and a divisor of 1 is left out
        Node::Bin(Bin::Div, a, b) if constant(e, b, depth) => {
            let derivative = rec(a);
            (derivative.is_some() || literal(e, b) == Some(1.0))
                .then_some(derivative)
                .flatten()
        }
        // `derivativePower` with a literal exponent: the exponent 0 gives the
        // leaf 0; the derivative ends in a product with the derivative of the
        // base, which a final factor of 2 or another integer turns into a node
        Node::Bin(Bin::Pow, a, b) => match literal(e, b) {
            Some(0.0) => zero,
            Some(v) if v == 1.0 || !math::is_integer(v) => rec(a),
            _ => None,
        },
        _ => None,
    }
}

struct Walker<'a> {
    ctx: Ctx<'a, true>,
    /// The value of the function variable, which `sgn`'s derivative reads.
    x: f64,
    budget: &'a Lists,
}

impl Walker<'_> {
    /// The gradient of a distribution function of `x`: the rules walk the
    /// tree its `Algo*DF` builds ([`distribution_tree`]).
    fn distribution(&self, i: u32, depth: u32) -> Option<f64> {
        let c = self.ctx.c;
        if !self.budget.charge(self.ctx.e.nodes.len() as u64) {
            return None;
        }
        let mut b = Builder::function(self.ctx.e);
        let Some(root) = distribution_tree(c, &mut b, i) else {
            return Some(f64::NAN);
        };
        let Ok(parsed) = b.finish(c, root) else {
            return Some(f64::NAN);
        };
        let entry = super::function_entry(c, parsed);
        let env = Env::Value(self.x);
        Walker {
            ctx: Ctx {
                meter: Some(self.budget),
                ..Ctx::new(c, &entry, &env)
            },
            x: self.x,
            budget: self.budget,
        }
        .gradient(entry.root, depth)
    }

    fn node(&self, i: u32) -> Node {
        self.ctx.e.nodes[i as usize]
    }

    fn value(&self, i: u32) -> f64 {
        self.ctx.fast(i)
    }

    fn angle(&self, i: u32) -> bool {
        matches!(self.ctx.e.tys[i as usize], Ty::Num(power) if power > 0)
    }

    /// The gradient of node `i`. `None` when the budget ran out; `NaN`
    /// where GeoGebra's derivative tree is `Double.NaN`.
    fn gradient(&mut self, i: u32, depth: u32) -> Option<f64> {
        if !self.budget.charge(1) {
            return None;
        }
        let depth = depth.checked_sub(1)?;
        if let Some(rational) = self.ctx.e.cas_quotient(i) {
            return rational.slope(self.x, |n| self.budget.charge(n));
        }
        Some(match self.node(i) {
            Node::Num(_) | Node::MinusOne | Node::Degree | Node::AngleLiteral(_) | Node::Imaginary | Node::Obj(_)
            | Node::VarY
            // the variable of a `Sum` or `Product` around the node
            | Node::Local(_, Elem::Num) => 0.0,
            Node::Bool(_) => 0.0,
            Node::Var => 1.0,
            Node::Call(op @ (CallOp::Fold | CallOp::SumFold), first, 4)
                if self.reads_variable(i)? =>
            {
                self.fold(op, first, depth)?
            }
            Node::ListOp(op @ (ListOp::Sum | ListOp::Product), list, limit)
                if self.ctx.e.tys[list as usize] == Ty::List(Elem::Function) =>
            {
                self.function_fold(op, list, limit, depth)?
            }
            // a command is an object of its own: constant where it does not
            // read the variable
            Node::Call(..) | Node::ListOp(..) | Node::Cmd(..) => {
                if self.reads_variable(i)? {
                    f64::NAN
                } else {
                    0.0
                }
            }
            Node::FnName(_) => f64::NAN,
            // No rule for the financial commands, as GeoGebra's derivative
            // tree has none for the operations behind them.
            Node::Financial(..) | Node::Random(..) | Node::RandomList(..) => f64::NAN,
            Node::Un(Un::FractionalPart, arg) => self.gradient(arg, depth)?,
            Node::Un(Un::Floor | Un::Ceil | Un::Round, _) => 0.0,
            Node::Un(Un::Length, arg) => {
                if self.reads_variable(arg)? {
                    f64::NAN
                } else {
                    0.0
                }
            }
            // The rule is the tree `0 / x`, regardless of the argument.
            Node::Un(Un::Sgn, _) => 0.0 / self.x,
            Node::Un(op, arg) => {
                let (u, du) = (self.value(arg), self.gradient(arg, depth)?);
                self.unary(op, u, du, self.angle(arg))
            }
            Node::Bin(op, a, b) => self.binary(op, a, b, depth)?,
            Node::Probability(op, _) if op.is_function() => self.distribution(i, depth)?,
            Node::Apply(f, arg) => {
                // `f'` applied to the argument, times the argument's own
                // derivative (`Operation.FUNCTION` of the derivative).
                let arg_value = self.value(arg);
                let expanded = self.ctx.application_entry(f);
                let df = if let Some(e) = expanded {
                    gradient_at(self.ctx.c, e, arg_value, self.budget, depth)?
                } else if let Some((a, b, _)) = self.ctx.c.raw_carrier(f) {
                    -a / b
                } else if let Some([_, slope, square]) =
                    super::evaluatable::coefficients(self.ctx.c, f)
                {
                    2.0 * square * arg_value + slope
                } else {
                    applied_slope(self.ctx.c, f, arg_value, self.budget, depth)
                        .unwrap_or(f64::NAN)
                };
                // A constant body can omit the argument derivative. A
                // typed body with a live zero slope still differentiates it.
                if df == 0.0 && super::evaluatable::is_evaluatable(self.ctx.c.kind(f)) {
                    if let Some(body) = expanded {
                        if !self.line_body_reads_argument(body)? {
                            return Some(df);
                        }
                    } else {
                        return Some(df);
                    }
                }
                df * self.gradient(arg, depth)?
            }
            Node::If(mode, cond, then, rest) => {
                // `Operation.IF` and `IF_LIST` keep the condition and
                // differentiate the branches, so evaluating the derivative
                // picks a branch exactly as `conditional` does.
                let (value, defined) = match self.ctx.full(cond).val {
                    Val::B(v, d) => (v, d),
                    _ => (false, false),
                };
                if mode == IfMode::Else && !defined {
                    f64::NAN
                } else if value {
                    self.gradient(then, depth)?
                } else if rest != NONE {
                    self.gradient(rest, depth)?
                } else {
                    f64::NAN
                }
            }
            Node::Tuple(..)
            | Node::Polar(..)
            | Node::Vector(_)
            | Node::Inverse(_)
            | Node::Dilate(..)
            | Node::Transform(..)
            | Node::ItemObject(_)
            | Node::List(..)
            | Node::CellItem(..)
            | Node::CellWatch(..)
            | Node::CellRange(..)
            | Node::CellLookup(..)
            | Node::Item(_)
            | Node::Range(..)
            | Node::Seq(..)
            | Node::Local(..)
            | Node::Apply2(..) | Node::ApplyN(..)
            | Node::Side(..)
            | Node::Relation { .. }
            | Node::Text
            | Node::TextCmd(..)
            | Node::Base { .. }
            | Node::Probability(..)
            | Node::FunctionObject(_)
            | Node::Extremum(..)
            | Node::SystemFunction(..)
            | Node::RootList(..)
            | Node::InequalityVertices(..)
            | Node::FunctionAsymptotes(..)
            | Node::VertexForm(..)
            | Node::Iteration { .. }
            | Node::Cas(..)
            | Node::CasVariable(_)
            | Node::PolynomialPart(..)
            | Node::Algebra(..)
            // no rule for the incomplete beta functions (`Derivative`)
            | Node::BetaIncomplete { .. }
            | Node::ObjectDefined(_)
            | Node::Defined(..)
            | Node::Filter { .. } => f64::NAN,
            // A bound of a named interval does not depend on the variable.
            Node::IntervalBound(..) => 0.0,
        })
    }

    /// The gradient of a `Sum` or `Product` over a range: that of the sum or
    /// product of its terms.
    fn fold(&self, op: CallOp, first: u32, depth: u32) -> Option<f64> {
        let (Node::Item(body), Node::Local(variable, _)) = (self.node(first), self.node(first + 1))
        else {
            return Some(f64::NAN);
        };
        let Some(values) = fold_values(
            self.ctx.full_number(first + 2),
            self.ctx.full_number(first + 3),
        ) else {
            return Some(f64::NAN);
        };
        let mut result: Option<(f64, f64)> = None;
        for value in values {
            if !self.budget.charge(1) {
                return None;
            }
            let local = Local {
                depth: variable,
                value: Val::N(value),
                run: None,
                vector: false,
                text: None,
                object: None,
                up: self.ctx.locals,
                position: 0,
            };
            let mut term = Walker {
                ctx: Ctx {
                    locals: Some(&local),
                    ..self.ctx
                },
                x: self.x,
                budget: self.budget,
            };
            let slope = term.gradient(body, depth)?;
            result = Some(match (result, op) {
                (None, CallOp::Fold) => (term.value(body), slope),
                (None, _) => (0.0, slope),
                (Some((product, sum)), CallOp::Fold) => {
                    let factor = term.value(body);
                    (product * factor, product * slope + factor * sum)
                }
                (Some((_, sum)), _) => (0.0, sum + slope),
            });
        }
        Some(result.map_or(f64::NAN, |(_, slope)| slope))
    }

    /// Apply the product rule directly so a zero factor is well-defined.
    fn function_fold(&self, op: ListOp, list: u32, limit: u32, depth: u32) -> Option<f64> {
        let c = self.ctx.c;
        let Some(terms) = self.ctx.function_fold_terms(list, limit) else {
            return Some(f64::NAN);
        };
        let mut product = 1.0;
        let mut result = 0.0;
        for (index, term) in terms.iter().enumerate() {
            let slope = match (term.object_id(), term.function_tree()) {
                _ if term.numeric_cell().is_some() => 0.0,
                (Some(id), _) => applied_slope(c, id, self.x, self.budget, depth)?,
                (None, Some(tree)) => gradient_at(c, tree, self.x, self.budget, depth)?,
                (None, None) => f64::NAN,
            };
            if op == ListOp::Product {
                let factor = self.ctx.fold_value(term, self.x)?;
                result = if index == 0 {
                    slope
                } else {
                    product * slope + factor * result
                };
                product *= factor;
            } else {
                result += slope;
            }
        }
        Some(result)
    }

    /// `Derivative.get` of a unary operation. The auxiliary operations are
    /// evaluated as GeoGebra's derivative tree evaluates them: `sin`,
    /// `cos` and the powers take `ExpressionNode.evaluateDouble`'s fast
    /// path, the other functions the full evaluator (`scalar`).
    fn unary(&self, op: Un, u: f64, du: f64, angle: bool) -> f64 {
        let f = |op: Un| scalar(op, u, angle);
        let squared = |v: f64| math::java_pow(v, 2.0);
        match op {
            Un::Sin => u.cos() * du,
            Un::Cos => -(u.sin() * du),
            Un::Tan => squared(f(Un::Sec)) * du,
            Un::Sec => (f(Un::Sec) * f(Un::Tan)) * du,
            Un::Csc => -((f(Un::Csc) * f(Un::Cot)) * du),
            Un::Cot => -(squared(f(Un::Csc)) * du),
            Un::Sinh => f(Un::Cosh) * du,
            Un::Cosh => f(Un::Sinh) * du,
            Un::Tanh => squared(f(Un::Sech)) * du,
            Un::Sech => -((f(Un::Sech) * f(Un::Tanh)) * du),
            Un::Csch => -((f(Un::Csch) * f(Un::Coth)) * du),
            Un::Coth => -(squared(f(Un::Csch)) * du),
            // `subtractR(1)` builds `1 - f`, so `asin` and `acos` take the
            // ordinary square root domain.
            Un::Asin | Un::AsinD => du / (1.0 - squared(u)).sqrt(),
            Un::Acos | Un::AcosD => -(du / (1.0 - squared(u)).sqrt()),
            Un::Atan | Un::AtanD => du / (squared(u) + 1.0),
            Un::Asinh => du / (squared(u) + 1.0).sqrt(),
            Un::Acosh => du / ((u + 1.0).sqrt() * (u - 1.0).sqrt()),
            Un::Atanh => du / (1.0 - squared(u)),
            Un::Sqrt => (du * math::java_pow(u, -0.5)) / 2.0,
            Un::Cbrt => (du / math::cbrt(squared(u))) / 3.0,
            Un::Abs => (du * u) / u.abs(),
            Un::FractionalPart | Un::Floor | Un::Ceil | Un::Round | Un::Sgn | Un::Length => {
                unreachable!()
            }
            Un::Exp => du * u.exp(),
            Un::Ln => du / u,
            // `Derivative` has no rule for the functions of a complex number
            // `Derivative`: no derivative of `zeta`
            Un::Real | Un::Imaginary | Un::Conjugate | Un::Arg | Un::Alt | Un::Zeta => f64::NAN,
            // `u' / (exp(LambertW(u)) + u)`
            Un::LambertW => du / (f(Un::LambertW).exp() + u),
            Un::Log10 => (du / u) / LN_10,
            Un::Log2 => (du / u) / LN_2,
            Un::Gamma => (self.digamma(u) * super::special::gamma(u)) * du,
            Un::Factorial => (self.digamma(u + 1.0) * math::factorial(u)) * du,
            // `Derivative`: `u' sin(u) / u`, `u' cos(u) / u` and `u' exp(u) / u`
            Un::Si => du * (libm::sin(u) / u),
            Un::Ci => du * (libm::cos(u) / u),
            Un::Ei => du * (libm::exp(u) / u),
            // `(u' 2) / (exp(u²) sqrt(π))`
            Un::Erf => (du * 2.0) / (squared(u).exp() * std::f64::consts::PI.sqrt()),
            // `u' polygamma(1, u)`
            Un::Psi => {
                let trigamma = if self.budget.charge(math::recursion_steps(u)) {
                    math::trigamma(u)
                } else {
                    f64::NAN
                };
                du * trigamma
            }
            // the derivative tree is `Dirac(u, fv)`: the delta of `u`, not
            // times `u'`
            Un::Dirac | Un::Heaviside => {
                if u == 0.0 {
                    f64::INFINITY
                } else {
                    0.0
                }
            }
            Un::X | Un::Y | Un::Z | Un::Not => 0.0,
        }
    }

    fn digamma(&self, x: f64) -> f64 {
        if self.budget.charge(math::recursion_steps(x)) {
            math::digamma(x)
        } else {
            f64::NAN
        }
    }

    /// `Derivative.get` of a binary operation.
    fn binary(&mut self, op: Bin, a: u32, b: u32, depth: u32) -> Option<f64> {
        Some(match op {
            Bin::Add => self.gradient(a, depth)? + self.gradient(b, depth)?,
            Bin::Sub => self.gradient(a, depth)? - self.gradient(b, depth)?,
            Bin::Mul => {
                let (u, v) = (self.value(a), self.value(b));
                // a constant factor comes out, GeoGebra's right one first
                match (self.number_constant(b)?, self.number_constant(a)?) {
                    (Some(v), _) => self.gradient(a, depth)? * v,
                    (None, Some(u)) => self.gradient(b, depth)? * u,
                    (None, None) => {
                        (u * self.gradient(b, depth)?) + (v * self.gradient(a, depth)?)
                    }
                }
            }
            Bin::Div => {
                if let Some(v) = self.number_constant(b)? {
                    // `divideSimplify`: dividing by 1 keeps the numerator,
                    // and a constant numerator of 0 stays 0.
                    if v == 1.0 {
                        self.gradient(a, depth)?
                    } else if v == 0.0 && !self.reads_variable(a)? {
                        0.0
                    } else {
                        self.gradient(a, depth)? / v
                    }
                } else if let Node::Bin(Bin::Pow, rl, rr) = self.node(b) {
                    // `(f / g^n)'` with a constant exponent `n`
                    if !self.reads_variable(rr)? {
                        let (r, n, u) = (self.value(rl), self.value(rr), self.value(a));
                        let dr = self.gradient(rl, depth)?;
                        let da = self.gradient(a, depth)?;
                        ((da * r) - ((dr * u) * n)) / math::java_pow(r, n + 1.0)
                    } else {
                        self.quotient(a, b, depth)?
                    }
                } else {
                    self.quotient(a, b, depth)?
                }
            }
            Bin::RootPow => {
                if let Node::Bin(Bin::Div, _, degree) = self.node(b) {
                    if !self.reads_variable(degree)? {
                        let (base, n) = (self.value(a), self.value(degree));
                        let root = math::nth_root(base, n);
                        return Some((self.gradient(a, depth)? * root) / (base * n));
                    }
                }
                self.power(a, b, depth)?
            }
            Bin::Pow => self.power(a, b, depth)?,
            Bin::Round2 | Bin::FoldCount => 0.0,
            Bin::Atan2 => {
                let (u, v) = (self.value(a), self.value(b));
                let (du, dv) = (self.gradient(a, depth)?, self.gradient(b, depth)?);
                ((du * v) - (dv * u)) / (math::java_pow(u, 2.0) + math::java_pow(v, 2.0))
            }
            Bin::LogB => {
                if let Some(base) = self.number_constant(a)? {
                    (self.gradient(b, depth)? / self.value(b)) / base.ln()
                } else {
                    // `(ln g / ln f)'` by the quotient rule
                    let (u, v) = (self.value(a), self.value(b));
                    let (du, dv) = (self.gradient(a, depth)?, self.gradient(b, depth)?);
                    let (num, den) = (v.ln(), u.ln());
                    let (dnum, dden) = (dv / v, du / u);
                    ((dnum * den) - (dden * num)) / (den * den)
                }
            }
            // `u' polygamma(n + 1, u)` for an order `n` that reads no variable
            Bin::Polygamma => {
                if let Some(order) = self.number_constant(a)? {
                    let u = self.value(b);
                    let polygamma = if self.budget.charge(math::recursion_steps(u)) {
                        math::polygamma(order + 1.0, u)
                    } else {
                        f64::NAN
                    };
                    self.gradient(b, depth)? * polygamma
                } else {
                    f64::NAN
                }
            }
            // `u' / (exp(LambertW(u, branch)) + u)`
            Bin::LambertW => {
                let u = self.value(a);
                let w = super::zeta::lambert_w(u, self.value(b));
                self.gradient(a, depth)? / (w.exp() + u)
            }
            // `x < c` and the other comparisons have derivative 0, so that
            // a product with one keeps the other factor's derivative
            Bin::Less | Bin::Greater | Bin::LessEqual | Bin::GreaterEqual | Bin::NotEqual => 0.0,
            _ => f64::NAN,
        })
    }

    /// The general quotient rule `(f / g)' = (f' g - g' f) / g²`.
    fn quotient(&mut self, a: u32, b: u32, depth: u32) -> Option<f64> {
        let (u, v) = (self.value(a), self.value(b));
        let (du, dv) = (self.gradient(a, depth)?, self.gradient(b, depth)?);
        Some(((du * v) - (dv * u)) / math::java_pow(v, 2.0))
    }

    /// `Derivative.derivativePower`.
    fn power(&mut self, a: u32, b: u32, depth: u32) -> Option<f64> {
        let Some(exponent) = self.number_constant(b)? else {
            // `f^g`: `f^g (g' ln f + g f'/f)`
            let (u, v) = (self.value(a), self.value(b));
            let (du, dv) = (self.gradient(a, depth)?, self.gradient(b, depth)?);
            let first = dv * u.ln();
            let second = (v * du) / u;
            return Some(math::java_pow(u, v) * (first + second));
        };
        if math::is_zero(exponent) {
            return Some(0.0);
        }
        let u = self.value(a);
        let du = self.gradient(a, depth)?;
        if self.reads_fold_variable(b)? {
            // no typed constant: `f^(n - 1) f' n` for every exponent
            Some((math::java_pow(u, exponent - 1.0) * du) * exponent)
        } else if math::is_equal(exponent, 2.0) {
            // `f²`: `2 f f'`
            Some((u * du) * exponent)
        } else if !math::is_integer(exponent) {
            // the fraction `p/q` the decimal is read as: `f^(p/q - 1) p/q f'`.
            // The exponent is a division node, so a negative base takes the
            // real root for an odd `q` (`calculateNegPower`).
            let (p, q) = decimal_to_fraction(exponent, STANDARD_PRECISION);
            if q == 0.0 {
                return Some(f64::NAN);
            }
            let power = if u < 0.0 {
                math::neg_power_integers(u, p - q, q)
                    .unwrap_or_else(|| math::java_pow(u, (p - q) / q))
            } else {
                math::java_pow(u, (p - q) / q)
            };
            Some(((power * p) / q) * du)
        } else {
            // `f^n`: `f^(n - 1) f' n`
            Some((math::java_pow(u, exponent - 1.0) * du) * exponent)
        }
    }

    /// `isNumberValue` and `!containsDeep(fv)`: a numeric subtree that
    /// reads no variable, with its current value.
    fn number_constant(&self, i: u32) -> Option<Option<f64>> {
        Some(
            (matches!(self.ctx.e.tys[i as usize], Ty::Num(_)) && !self.reads_variable(i)?)
                .then(|| self.value(i)),
        )
    }

    fn line_body_reads_argument(&self, body: &Entry) -> Option<bool> {
        if body.vars == 0 {
            return Some(false);
        }
        let literal_zero = |i| matches!(body.nodes[i as usize], Node::Num(v) if v == 0.0);
        let mut stack = vec![body.root];
        while let Some(i) = stack.pop() {
            if !self.budget.charge(1) {
                return None;
            }
            match body.nodes[i as usize] {
                Node::Var => return Some(true),
                Node::Bin(Bin::Mul, a, b) if literal_zero(a) || literal_zero(b) => (),
                Node::Bin(Bin::Pow, _, exponent) if literal_zero(exponent) => (),
                node => stack.extend(children(&node)),
            }
        }
        Some(false)
    }

    /// Whether the subtree at `i` reads the function variable
    /// (`containsDeep`).
    fn reads_variable(&self, i: u32) -> Option<bool> {
        self.reads(i, |node| match node {
            Node::Var | Node::VarY => true,
            Node::ListOp(ListOp::Sum | ListOp::Product, list, _) => {
                self.ctx.e.tys[list as usize] == Ty::List(Elem::Function)
            }
            Node::Local(_, element) => element != Elem::Num,
            _ => false,
        })
    }

    /// Whether the subtree at `i` reads the variable of a `Sum` or `Product`.
    fn reads_fold_variable(&self, i: u32) -> Option<bool> {
        self.reads(i, |node| matches!(node, Node::Local(..)))
    }

    fn reads(&self, i: u32, sought: impl Fn(Node) -> bool) -> Option<bool> {
        let mut stack = vec![i];
        while let Some(i) = stack.pop() {
            if !self.budget.charge(1) {
                return None;
            }
            let node = self.node(i);
            if sought(node) {
                return Some(true);
            }
            stack.extend(children(&node));
        }
        Some(false)
    }
}

/// `AlgoFractionText.decimalToFraction(decimal, accuracyFactor)`: a
/// continued fraction `numerator / denominator` within `accuracy` of
/// `decimal`.
pub(crate) fn decimal_to_fraction(decimal: f64, accuracy: f64) -> (f64, f64) {
    if decimal.is_nan() {
        return (0.0, 0.0);
    }
    if decimal == f64::INFINITY {
        return (1.0, 0.0);
    }
    if decimal == f64::NEG_INFINITY {
        return (-1.0, 0.0);
    }
    let sign = if decimal < 0.0 { -1.0 } else { 1.0 };
    let abs = decimal.abs();
    if (abs - abs.floor()).abs() < accuracy {
        // an exact integer, including 0
        return (abs * sign, 1.0);
    }
    if abs < 1e-19 {
        return (sign, 9999999999999999999.0);
    }
    if abs > 1e19 {
        return (9999999999999999999.0 * sign, 1.0);
    }
    let mut z = abs;
    let mut previous = 0.0;
    let mut denominator = 1.0;
    // There are fewer than 64 continued-fraction refinements before the
    // denominator exceeds the precision of a double.
    for _ in 0..64 {
        z = 1.0 / (z - z.floor());
        let scratch = denominator;
        denominator = denominator * z.floor() + previous;
        previous = scratch;
        let numerator = (abs * denominator + 0.5).floor();
        // `MyDouble.exactEqual(z, floor(z))` ends the loop
        if !((abs - numerator / denominator).abs() > accuracy && z != z.floor()) {
            return (sign * numerator, denominator);
        }
    }
    (0.0, 0.0)
}

#[cfg(test)]
mod rule_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::{eval::with_work_limit, work_done, MAX_OVERRUN};

    #[test]
    fn a_literal_zero_expression_is_a_leaf_zero_and_reads_no_variable() {
        let c = crate::script::load("n = 0\nf(x) = 0\ng(x) = n\nh(x) = 0 * x\nk(x) = x").unwrap();
        let shapes = |label: &str| {
            let d = FunctionDerivative::new(&c, c.id(label).unwrap()).unwrap();
            (
                d.literal_zero(),
                d.reads_variable(),
                d.derivative_leaf_zero(),
            )
        };
        // `f(x) = 0` holds the wrapped MyDouble; a number object is not one
        assert_eq!(shapes("f"), (Some(0.0), false, Some(0.0)));
        assert_eq!(shapes("g"), (None, false, Some(0.0)));
        // `0 * x` differentiates to the leaf 0, `x` to the leaf 1
        assert_eq!(shapes("h"), (None, true, Some(0.0)));
        assert_eq!(shapes("k"), (None, true, None));
    }

    #[test]
    fn derivative_trees_that_are_a_leaf_zero() {
        let c = crate::script::load(
            "f(x) = floor(x)\ng(x) = sin(floor(x))\nh(x) = cos(floor(x))\n\
             k(x) = -floor(x)\nm(x) = floor(x) * 3\np(x) = x - x\n\
             q(x) = floor(x) / 2\nr(x) = x^3\ns(x) = floor(x)^3\nt(x) = x^0.5",
        )
        .unwrap();
        let zero = |label: &str| {
            FunctionDerivative::new(&c, c.id(label).unwrap())
                .unwrap()
                .derivative_leaf_zero()
        };
        // `node(x).multiply(x')` keeps the zero leaf of a step function
        assert_eq!(zero("f"), Some(0.0));
        assert_eq!(zero("g"), Some(0.0));
        // a factor of -1 after the product makes a node
        assert_eq!(zero("h"), None);
        // `-floor(x)` is MinusOne in front of the step function: the zero
        // leaf stays, as under the constant factor 3 and the divisor 2
        assert_eq!(zero("k"), Some(0.0));
        assert_eq!(zero("m"), Some(0.0));
        assert_eq!(zero("p"), None);
        assert_eq!(zero("q"), Some(0.0));
        // `x^3` ends in a factor of 3; a non-integer exponent does not
        assert_eq!(zero("r"), None);
        assert_eq!(zero("s"), None);
        assert_eq!(zero("t"), None);
    }

    #[test]
    fn derivative_samples_and_nested_functions_share_one_work_budget() {
        let c = crate::script::load("f(x) = x^3 + sin(x)\ng(x) = f(f(x))").unwrap();
        let id = c.id("g").unwrap();
        let before = work_done();
        with_work_limit(200, || {
            let derivative = FunctionDerivative::new(&c, id).unwrap();
            assert!(derivative.slope(1.0).is_finite());
            assert!((0..100).any(|_| derivative.slope(1.0).is_nan()));
            assert!(derivative.value(1.0).is_nan());
            assert!(derivative.slope(1.0).is_nan());
        });
        assert!(work_done() - before <= 200 + MAX_OVERRUN);
    }
}
