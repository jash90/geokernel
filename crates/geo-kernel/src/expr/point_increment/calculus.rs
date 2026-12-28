//! Calculus expressions in the vertical increment read from a file.
//! These commands own no construction objects. A quadrature sample must
//! see the enclosing Zip or Sequence bindings and share their meter.

use crate::algo::calculus;
use crate::expr::eval::{Ctx, Env};
use crate::expr::{self, CallOp, Entry, Node, Ty};
use std::rc::Rc;

/// CmdIntegral uses the type of the last argument to distinguish
/// Integral(f, a, b, evaluate) from Integral(f, g, a, b).
pub(super) fn integrand_count(numeric: bool, len: u32, last: Ty) -> u32 {
    if len == 5 || len == 4 && !numeric && last != Ty::Bool {
        2
    } else {
        1
    }
}

pub(in crate::expr) fn step_call_type(
    op: CallOp,
    nodes: &[Node],
    tys: &[Ty],
    first: u32,
    len: u32,
) -> Result<Ty, String> {
    let args = &tys[first as usize..(first + len) as usize];
    let real = |ty: &Ty| matches!(ty, Ty::Num(_) | Ty::Function);
    let number = |ty: &Ty| matches!(ty, Ty::Num(_) | Ty::Bool);
    let variable = |index: u32| {
        matches!(nodes[(first+index) as usize],Node::Item(arg)
        if matches!(nodes[arg as usize],Node::Var|Node::Obj(_)) && matches!(tys[arg as usize],Ty::Num(_)))
    };
    match (op, args) {
        (CallOp::StepDifferentiate { .. }, [f]) if real(f) => Ok(Ty::Function),
        (CallOp::StepDifferentiate { .. }, [f, n]) if real(f) && number(n) => Ok(Ty::Function),
        (CallOp::StepDifferentiate { .. }, [f, _, n]) if real(f) && variable(1) && number(n) => {
            Ok(Ty::Function)
        }
        (CallOp::StepIntegral { .. }, [f]) if real(f) => Ok(Ty::Function),
        (CallOp::StepIntegral { .. }, [f, _]) if real(f) && variable(1) => Ok(Ty::Function),
        (CallOp::StepIntegral { .. }, [f, a, b] | [f, a, b, Ty::Bool])
            if real(f) && number(a) && number(b) =>
        {
            Ok(Ty::Num(0))
        }
        (CallOp::StepIntegral { numeric: false }, [f, g, a, Ty::Num(_)])
            if real(f) && real(g) && number(a) =>
        {
            Ok(Ty::Num(0))
        }
        (CallOp::StepIntegral { .. }, [f, g, a, b, Ty::Bool])
            if real(f) && real(g) && number(a) && number(b) =>
        {
            Ok(Ty::Num(0))
        }
        // AlgoIntegralNumericInterval constructs a function through
        // (startX, startY), rather than a definite area.
        (CallOp::StepIntegral { .. }, [f, a, b, Ty::Num(_)])
            if real(f) && number(a) && number(b) =>
        {
            Ok(Ty::Function)
        }
        _ => Err("invalid integral or derivative arguments".into()),
    }
}

impl expr::parse::Parser<'_> {
    /// Preserve the operator and its argument order when a function
    /// participates in an integrand. A following pair of parentheses
    /// multiplies an anonymous command result by its contents.
    pub(super) fn integrand_expression(&mut self, node: Node) -> Option<Node> {
        use expr::{Bin, Un};
        let function = |n| {
            matches!(
                self.node(n),
                Node::Call(CallOp::StepDifferentiate { .. }, ..)
                    | Node::Call(CallOp::StepIntegral { .. }, _, 1 | 2)
                    | Node::Call(CallOp::StepDerivative(_), _, 1)
            )
        };
        match node {
            Node::Bin(op @ (Bin::Mul | Bin::Div | Bin::Add | Bin::Sub | Bin::Pow), a, b) => {
                let (fa, fb) = (function(a), function(b));
                if !fa && !fb {
                    return None;
                }
                let a = if fa { self.integrand_value(a) } else { a };
                let b = if fb { self.integrand_value(b) } else { b };
                Some(Node::Bin(op, a, b))
            }
            Node::Un(Un::X, a) if function(a) => {
                let value = self.integrand_value(a);
                let x = self.push(Node::Var);
                Some(Node::Bin(Bin::Mul, value, x))
            }
            Node::Apply(id, a)
                if matches!(self.node(a), Node::Call(CallOp::StepDerivative(_), _, 1)) =>
            {
                Some(Node::Apply(id, self.integrand_value(a)))
            }
            _ => None,
        }
    }

    fn integrand_value(&mut self, arg: u32) -> u32 {
        let x = self.push(Node::Var);
        let first = self.call_run(&[arg, x]);
        self.push(Node::Call(CallOp::StepFunctionValue, first, 2))
    }
}

#[derive(Clone, Copy)]
enum Integrand {
    Expression(u32),
    // A cached symbolic NaN is a function, invalid at every x.
    RestoredNaN,
}

impl<const M: bool> Ctx<'_, M> {
    pub(in crate::expr) fn step_function_value(&self, first: u32) -> f64 {
        let Some(tree) = self.step_calculus_tree(self.step_arg(first)) else {
            return f64::NAN;
        };
        let Some(budget) = self.enter(&tree) else {
            return f64::NAN;
        };
        let env = Env::Value(self.variable());
        let inner = Ctx::<M> {
            meter: self.meter,
            budget,
            ..Ctx::new(self.c, &tree, &env)
        };
        inner.fast(tree.root)
    }

    fn step_arg(&self, index: u32) -> u32 {
        let Node::Item(arg) = self.node(index) else {
            unreachable!("call arguments are items")
        };
        arg
    }

    /// Resolve an object-valued If before testing the function. Its
    /// missing branch makes the whole input undefined at this update.
    fn step_integrand(&self, index: u32) -> Option<Integrand> {
        let mut operand = self.step_arg(index);
        while let Node::If(expr::IfMode::Algo, ..) = self.node(operand) {
            operand = self.if_alternative(operand)?;
        }
        let failed_derivative = |first, order| {
            let Node::FunctionObject(id) = self.node(self.step_arg(first)) else {
                return None;
            };
            self.note_step_derivative(id, order);
            calculus::restored_step_derivative(self.c, id, order).then_some(Integrand::RestoredNaN)
        };
        let defined = match self.node(operand) {
            Node::FunctionObject(id) => self.c.value(id) == crate::Value::Function,
            Node::Call(CallOp::StepDerivative(order), first, 1)
            | Node::Call(CallOp::StepFormalDerivative(order), first, 2) => {
                if !self.step_derivative_defined(first, order)? {
                    return failed_derivative(first, order);
                }
                true
            }
            Node::Call(CallOp::StepDifferentiate { numeric: false }, first, len) => {
                let order = self.step_order(first, len);
                if !order.is_finite() || order < 0. {
                    return None;
                }
                if let Node::FunctionObject(id) = self.node(self.step_arg(first)) {
                    if self.c.value(id) != crate::Value::Function {
                        return None;
                    }
                    if order > 0.
                        && !self.step_symbolic_available(self.application_entry(id)?, Some(id))?
                    {
                        return failed_derivative(first, order as u32);
                    }
                    true
                } else {
                    self.step_function_defined(operand)
                }
            }
            _ => true,
        };
        defined.then_some(Integrand::Expression(operand))
    }

    fn step_order(&self, first: u32, len: u32) -> f64 {
        if len == 1 || len == 2 && self.node(self.step_arg(first + 1)) == Node::Var {
            1.
        } else {
            (self.full_number(first + len - 1) + 0.5).floor()
        }
    }

    /// GeoNumeric.isDefined includes areas marked as shade-only.
    /// Keep that state (None) separate from an undefined number
    /// (Some(NaN)) until the caller asks for a numeric value.
    pub(in crate::expr) fn step_integral(
        &self,
        first: u32,
        len: u32,
        numeric: bool,
    ) -> Option<f64> {
        let last = self.e.tys[(first + len - 1) as usize];
        let count = integrand_count(numeric, len, last);
        let low = self.full_number(first + count);
        let high = self.full_number(first + count + 1);
        let evaluate = len == count + 2 || self.full_number(first + len - 1) != 0.;
        // AlgoIntegralDefinite keeps validButUndefined when a function
        // or a bound disappears on the next edit. A successful input
        // check clears it, even if the bounds have become equal.
        let history = self
            .meter
            .filter(|_| {
                count == 1
                    && !numeric
                    && !self.e.function
                    && self.locals.is_none()
                    && self.zip_sources.is_none()
            })
            .map(|m| &m.step_cache().memory);
        let invalid = || {
            let previous = history.is_some_and(|h| {
                h.borrow()
                    .as_ref()
                    .is_some_and(|s| s.shaded.contains(&first))
            });
            (evaluate && !previous).then_some(f64::NAN)
        };
        if low.is_nan() || high.is_nan() {
            return invalid();
        }
        // An undefined function is different from a defined function
        // with a nonfinite endpoint. AlgoIntegralDefinite checks the
        // object before the equal-bounds and special-integral branches.
        let Some(operand) = self.step_integrand(first) else {
            return invalid();
        };
        let other = if count == 2 {
            let Some(second) = self.step_integrand(first + 1) else {
                return invalid();
            };
            second
        } else {
            operand
        };
        let set_shade = |shaded| {
            if let Some(h) = history {
                if let Some(s) = h.borrow_mut().as_mut() {
                    if shaded {
                        s.shaded.insert(first);
                    } else {
                        s.shaded.remove(&first);
                    }
                }
            }
        };
        set_shade(false);
        if count == 1 && calculus::same_bounds(low, high) {
            return Some(0.);
        }
        if !evaluate {
            return None;
        }
        if calculus::same_bounds(low, high) {
            return Some(0.);
        }
        let special = count == 1 && !numeric;
        let (Integrand::Expression(operand), Integrand::Expression(other)) = (operand, other)
        else {
            set_shade(special);
            return (!special).then_some(f64::NAN);
        };
        if !low.is_finite() || !high.is_finite() {
            let table = match self.node(operand) {
                Node::FunctionObject(id) => expr::is_sampled_function(self.c, id),
                Node::Call(CallOp::StepIntegral { numeric: true }, _, 4) => {
                    self.step_calculus_tree(operand).is_none()
                }
                _ => false,
            };
            set_shade(special && !table);
            return (!special || table).then_some(f64::NAN);
        }
        // A nested integral binds its own x. With surrounding list
        // locals the function has to be a fixed named object, and the
        // bounds must be read again for each row.
        let cache = self.meter.filter(|_| {
            !self.e.function
                && matches!(self.env, Env::Value(_))
                && ((self.locals.is_none() && self.zip_sources.is_none())
                    || (count == 1 && matches!(self.node(operand), Node::FunctionObject(_))))
        });
        if let Some((_, _, _, area)) = cache
            .and_then(|m| m.step_cache().area.get())
            .filter(|&(key, a, b, _)| key == first && a == low && b == high)
        {
            return Some(area);
        }
        let Some(area) = self.step_area(operand, low, high) else {
            let shade = special && !self.meter.is_some_and(|m| m.over());
            set_shade(shade);
            return (!shade).then_some(f64::NAN);
        };
        let value = if count == 1 || area.is_nan() {
            area
        } else {
            area - self.step_area(other, low, high).unwrap_or(f64::NAN)
        };
        if let Some(meter) = cache.filter(|m| !m.over()) {
            meter.step_cache().area.set(Some((first, low, high, value)));
        }
        Some(value)
    }

    fn step_area(&self, arg: u32, low: f64, high: f64) -> Option<f64> {
        let Some(meter) = self.meter else {
            return Some(f64::NAN);
        };
        if !meter.charge(1) {
            return Some(f64::NAN);
        }
        match self.node(arg) {
            Node::FunctionObject(id) => {
                if let Some(tree) = self.application_entry(id) {
                    return self.step_tree_area(tree, low, high);
                }
                let f = |x| self.c.function_value(id, x).unwrap_or(f64::NAN);
                let area = calculus::step_quadrature(self.c, None, &f, low, high);
                // Data and freehand functions skip the special integral.
                return if expr::is_sampled_function(self.c, id) {
                    Some(area.unwrap_or(f64::NAN))
                } else {
                    area
                };
            }
            Node::If(..) if self.e.tys[arg as usize] == Ty::Function => {
                return self
                    .if_alternative(arg)
                    .map_or(Some(f64::NAN), |next| self.step_area(next, low, high));
            }
            Node::Call(CallOp::StepFormalDerivative(order), first, 2)
            | Node::Call(CallOp::StepDerivative(order), first, 1) => {
                if self.step_derivative_defined(first, order) != Some(true) {
                    return Some(f64::NAN);
                }
                if self.e.tys[arg as usize] == Ty::Function
                    || self.node(self.step_arg(first + 1)) == Node::Var
                {
                    let Some(tree) = self.step_derivative_entry(first, order) else {
                        return Some(f64::NAN);
                    };
                    return calculus::sampled_prime_area(self.c, &tree, low, high, |n| {
                        meter.charge(n)
                    })
                    .map_or_else(|| self.step_tree_area(&tree, low, high), Some);
                }
            }
            Node::Call(CallOp::StepIntegral { numeric: true }, first, 4)
                if self.e.tys[arg as usize] == Ty::Function =>
            {
                return self.step_interval_area(arg, first, low, high);
            }
            Node::Call(CallOp::StepDifferentiate { .. } | CallOp::StepIntegral { .. }, ..)
                if self.e.tys[arg as usize] == Ty::Function =>
            {
                return self
                    .step_calculus_tree(arg)
                    .map_or(Some(f64::NAN), |tree| self.step_tree_area(&tree, low, high));
            }
            Node::Un(expr::Un::Sqrt, _) => {
                if let Some(area) = self.step_radical_area(arg, low, high) {
                    return Some(area);
                }
            }
            Node::Un(expr::Un::Sin | expr::Un::Cos, _) => {
                if let Some(area) = self.step_trig_area(arg, low, high) {
                    return Some(area);
                }
            }
            Node::If(..) if self.locals.is_none() && self.zip_sources.is_none() => {
                if let Some(tree) = self.subtree_entry(arg) {
                    return self.step_tree_area(&tree, low, high);
                }
            }
            _ => (),
        }
        let sample = |x| {
            let mark = meter.len();
            let inner = Ctx {
                env: &Env::Value(x),
                ..*self
            };
            let y = inner.fast(arg);
            meter.truncate(mark);
            y
        };
        calculus::step_quadrature(self.c, None, &sample, low, high)
    }

    fn step_interval_area(&self, arg: u32, first: u32, low: f64, high: f64) -> Option<f64> {
        let Some(meter) = self.meter else {
            return Some(f64::NAN);
        };
        if let Some(tree) = self.step_calculus_tree(arg) {
            // The analytic interval is a single guarded antiderivative.
            // Test the guard at both endpoints once, then integrate its
            // payload on the covered interval.
            let Node::If(expr::IfMode::List, _, value, expr::NONE) = tree.nodes[tree.root as usize]
            else {
                return self.step_tree_area(&tree, low, high);
            };
            let Some(budget) = self.enter(&tree) else {
                return Some(f64::NAN);
            };
            let sample = |i, x| {
                let env = Env::Value(x);
                let inner = Ctx::<M> {
                    meter: self.meter,
                    budget,
                    ..Ctx::new(self.c, &tree, &env)
                };
                inner.fast(i)
            };
            if !sample(tree.root, low).is_finite() || !sample(tree.root, high).is_finite() {
                return None;
            }
            // The interval expression adds a constant to the primitive.
            // Specialise fixed scalar multiples of x and sin/cos so
            // nested integrals need not walk the tree for every sample.
            if let Some(area) = self.simple_primitive(first, &tree, value, low, high) {
                return Some(area);
            }
            return calculus::step_quadrature(self.c, None, &|x| sample(value, x), low, high);
        }
        if !meter.charge(1) {
            return Some(f64::NAN);
        }
        let root = self.step_arg(first);
        let tmp;
        let source = match self.node(root) {
            Node::FunctionObject(id) => self.application_entry(id),
            _ => {
                tmp = self.subtree_entry(root);
                tmp.as_ref()
            }
        };
        let Some(source) = source else {
            return Some(f64::NAN);
        };
        let interval = (
            self.full_number(first + 1),
            self.full_number(first + 2),
            self.full_number(first + 3),
        );
        // A table with an out-of-range query yields a plain undefined
        // area. Unlike a formula it cannot use the special integral.
        Some(
            calculus::sampled_interval_area(self.c, source, interval, (low, high), |n| {
                meter.charge(n)
            })
            .unwrap_or(f64::NAN),
        )
    }

    fn simple_primitive(
        &self,
        first: u32,
        tree: &Entry,
        value: u32,
        low: f64,
        high: f64,
    ) -> Option<f64> {
        use expr::Bin;
        let Node::Bin(Bin::Add, _, constant) = tree.nodes[value as usize] else {
            return None;
        };
        let Node::Num(offset) = tree.nodes[constant as usize] else {
            return None;
        };
        let Node::FunctionObject(id) = self.node(self.step_arg(first)) else {
            return None;
        };
        let source = self.application_entry(id)?;
        let env = Env::None;
        let ctx = Ctx::<M> {
            meter: self.meter,
            budget: self.enter(source)?,
            ..Ctx::new(self.c, source, &env)
        };
        if let Some(k) = ctx.step_multiple(source.root) {
            let square = |x: f64| {
                if self.stop(4) {
                    f64::NAN
                } else {
                    (x * x / 2.) * k + offset
                }
            };
            return calculus::step_quadrature(self.c, None, &square, low, high);
        }
        let (k, cosine) = ctx.step_trig_factor(source.root)?;
        if k == 0. {
            return None;
        }
        let trig = |x: f64| {
            if self.stop(expr::eval::FUNCTION + 3) {
                return f64::NAN;
            }
            let n = expr::math::trig(k * x, !cosine);
            (if cosine { n } else { -n }) / k + offset
        };
        calculus::step_quadrature(self.c, None, &trig, low, high)
    }

    fn step_tree_area(&self, tree: &Entry, low: f64, high: f64) -> Option<f64> {
        let Some(budget) = self.enter(tree) else {
            return Some(f64::NAN);
        };
        let env = Env::None;
        let outer = Ctx::<M> {
            meter: self.meter,
            budget,
            ..Ctx::new(self.c, tree, &env)
        };
        if let Some(area) = outer.step_radical_area(tree.root, low, high) {
            return Some(area);
        }
        if let Some(area) = outer.step_trig_area(tree.root, low, high) {
            return Some(area);
        }
        let sample = |x| {
            let env: Env<'_, M> = Env::Value(x);
            let ctx = Ctx {
                meter: self.meter,
                budget,
                ..Ctx::new(self.c, tree, &env)
            };
            ctx.fast(tree.root)
        };
        calculus::step_quadrature(self.c, Some(tree), &sample, low, high)
    }

    /// sqrt(x-a) and sqrt(a-x) have a singular derivative at the
    /// endpoint. Every bisection next to it encounters the same
    /// scaled integrand. Its mean is two thirds of the other endpoint.
    fn step_radical_area(&self, root: u32, low: f64, high: f64) -> Option<f64> {
        use expr::Bin;
        let Node::Un(expr::Un::Sqrt, arg) = self.node(root) else {
            return None;
        };
        let constant = |i| match self.node(i) {
            Node::Num(n) => Some(n),
            Node::Obj(id) => match self.c.value(id) {
                crate::Value::Number(n) => Some(n),
                _ => None,
            },
            _ => None,
        };
        let (zero, increasing) = match self.node(arg) {
            Node::Var => (0., true),
            Node::Bin(Bin::Sub, a, b) if self.node(a) == Node::Var => (constant(b)?, true),
            Node::Bin(Bin::Sub, a, b) if self.node(b) == Node::Var => (constant(a)?, false),
            Node::Bin(Bin::Add, a, b) if self.node(a) == Node::Var => (-constant(b)?, true),
            Node::Bin(Bin::Add, a, b) if self.node(b) == Node::Var => (-constant(a)?, true),
            _ => return None,
        };
        let other = if zero == low {
            high
        } else if zero == high {
            low
        } else {
            return None;
        };
        if (other > zero) != increasing || self.stop(expr::eval::FUNCTION + 5) {
            return None;
        }
        let width = high - low;
        let area = (2. / 3.) * width.abs().sqrt() * width;
        area.is_finite().then_some(area)
    }

    fn step_trig_area(&self, root: u32, low: f64, high: f64) -> Option<f64> {
        use expr::Un;
        if let Node::Un(op @ (Un::Sin | Un::Cos), arg) = self.node(root) {
            if let Node::Bin(expr::Bin::Pow, x, power) = self.node(arg) {
                if self.node(x) == Node::Var && self.node(power) == Node::Num(2.) {
                    let meter = self.meter.or(self.lists)?;
                    return crate::algo::elliptic::quadratic_area(
                        low,
                        high,
                        op == Un::Cos,
                        |work| meter.charge(work),
                    );
                }
            }
        }
        // Read a fixed coefficient once. The adaptive rule compares
        // absolute areas, so it must run on the original interval.
        if let Some((factor, cosine)) = self.step_trig_factor(root) {
            // For a few periods the Gauss sums at symmetric nodes
            // can be paired. Keep sampling large arguments directly
            // to avoid reducing a phase through a rounded product.
            if (factor * (high - low)).abs() <= 4. * std::f64::consts::PI
                && (factor * low).abs().max((factor * high).abs()) < 64.
            {
                let Some(meter) = self.meter else {
                    return Some(f64::NAN);
                };
                return Some(
                    crate::algo::elliptic::harmonic_area(low, high, factor, cosine, |t, cos| {
                        meter
                            .charge(expr::eval::FUNCTION + 1)
                            .then(|| expr::math::trig(t, cos))
                    })
                    .unwrap_or(f64::NAN),
                );
            }
            let sample = |x| {
                if self.stop(expr::eval::FUNCTION) {
                    return f64::NAN;
                }
                expr::math::trig(x * factor, cosine)
            };
            return Some(
                calculus::step_quadrature(self.c, None, &sample, low, high).unwrap_or(f64::NAN),
            );
        }
        None
    }

    fn step_trig_factor(&self, root: u32) -> Option<(f64, bool)> {
        let tree = self.e;
        use expr::Un;
        let Node::Un(op @ (Un::Sin | Un::Cos), arg) = tree.nodes[root as usize] else {
            return None;
        };
        Some((self.step_multiple(arg)?, op == Un::Cos))
    }

    fn step_multiple(&self, arg: u32) -> Option<f64> {
        let tree = self.e;
        let Node::Bin(expr::Bin::Mul, left, right) = tree.nodes[arg as usize] else {
            return None;
        };
        let factor = match (tree.nodes[left as usize], tree.nodes[right as usize]) {
            (Node::Var, _) => right,
            (_, Node::Var) => left,
            _ => return None,
        };
        let value = match tree.nodes[factor as usize] {
            Node::Obj(id) => {
                let crate::Value::Number(n) = self.c.value(id) else {
                    return None;
                };
                n
            }
            Node::Num(value) => value,
            // A definite integral binds its own x. Re-evaluating the
            // coefficient at every sample would repeat the inner
            // quadrature, even after the list row has been captured.
            Node::Call(CallOp::StepIntegral { .. }, _, 3..=5) | Node::Local(..)
                if matches!(tree.tys[factor as usize], Ty::Num(_)) =>
            {
                self.full_number(factor)
            }
            _ => return None,
        };
        if !value.is_finite() || self.stop(4) {
            return None;
        }
        Some(value)
    }

    pub(in crate::expr) fn step_function_defined(&self, i: u32) -> bool {
        self.step_calculus_tree(i).is_some_and(
            |tree| !matches!(tree.nodes[tree.root as usize],Node::Num(v) if v.is_nan()),
        )
    }

    /// Build the temporary function only when a consumer asks for it.
    /// No numeric samples or formulae survive a change of the document.
    fn step_calculus_tree(&self, i: u32) -> Option<Rc<Entry>> {
        let Node::Call(op, first, len) = self.node(i) else {
            return None;
        };
        let meter = self.meter?;
        if !meter.charge(1) {
            return None;
        }
        if let CallOp::StepDerivative(order) = op {
            if !self.step_derivative_defined(first, order)? {
                return None;
            }
            return self.step_derivative_entry(first, order);
        }
        let root = self.step_arg(first);
        let source = if let Node::FunctionObject(id) = self.node(root) {
            Some(id)
        } else {
            None
        };
        let temp;
        let function = match self.node(root) {
            Node::FunctionObject(id) => self.application_entry(id)?,
            _ => {
                temp = self.subtree_entry(root)?;
                &temp
            }
        };
        let parsed = match op {
            CallOp::StepDifferentiate { numeric } => {
                let order = self.step_order(first, len);
                if !order.is_finite()
                    || order < 0.
                    || (source.is_none() || order == 0.)
                        && !meter.charge(function.nodes.len() as u64)
                {
                    return None;
                }
                if order == 0. {
                    return Some(Rc::new(function.clone()));
                }
                if !numeric && !self.step_symbolic_available(function, source)? {
                    if let Some(id) = source {
                        self.note_step_derivative(id, order as u32);
                    }
                    return None;
                }
                if !meter.charge(order as u64) {
                    return None;
                }
                if matches!(self.node(root), Node::FunctionObject(_)) {
                    return self.step_derivative_entry(first, order as u32);
                }
                // An anonymous function is differentiated a single
                // order at a time, just like a named function.
                let mut current = None;
                for _ in 0..order as u32 {
                    let entry = current.as_ref().unwrap_or(function);
                    if !meter.charge(entry.nodes.len() as u64) {
                        return None;
                    }
                    let Some(parsed) = calculus::derivative_tree(self.c, entry, 1, false) else {
                        meter.give_up();
                        return None;
                    };
                    if !meter.charge(parsed.nodes.len() as u64) {
                        return None;
                    }
                    current = Some(expr::function_entry(self.c, parsed));
                }
                return current.map(Rc::new);
            }
            CallOp::StepIntegral { numeric: true } if len == 4 => {
                let x0 = self.full_number(first + 1);
                let y0 = self.full_number(first + 2);
                let x1 = self.full_number(first + 3);
                if !meter.charge(function.nodes.len() as u64) {
                    return None;
                }
                calculus::numeric_interval_expression(
                    self.c,
                    function,
                    Node::Num(x0),
                    x0,
                    y0,
                    Node::Num(x1),
                )?
            }
            CallOp::StepIntegral { numeric } if len <= 2 => {
                if !meter.charge(function.nodes.len() as u64) {
                    return None;
                }
                if numeric {
                    calculus::rule_integral(self.c, function)?
                } else {
                    if !self.step_symbolic_available(function, source)? {
                        return None;
                    }
                    calculus::polynomial_antiderivative(self.c, function).or_else(|| {
                        expr::has_cas()
                            .then(|| calculus::rule_integral(self.c, function))
                            .flatten()
                    })?
                }
            }
            _ => return None,
        };
        if !meter.charge(parsed.nodes.len() as u64) {
            return None;
        }
        Some(Rc::new(expr::function_entry(self.c, parsed)))
    }
}
