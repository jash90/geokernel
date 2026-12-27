// Licensed under the EUPL 1.2.

// GeoImplicitCurve evaluates its two-variable function even when the equation
// has no coefficient matrix. Retain the two entries so the same dependencies
// feed the value, the path and the displayed equation.
use super::{eval, parse, quadtree, Construction, Def, Entry, Id, Node, Polynomial};
use quadtree::Surface;

/// The work of one trace of an expression curve, which keeps the points found
/// inside it. The reference has no such limit; crossing waves need up to
/// 9,000,000 units.
const TRACE_ALLOWANCE: u64 = 40_000_000;

pub(in crate::expr::equation) fn supports_residual(sides: &[parse::Parsed; 2]) -> bool {
    sides
        .iter()
        .all(|side| supports_side(side.depth, &side.nodes))
}

pub(super) fn supports_side(depth: u32, nodes: &[Node]) -> bool {
    depth <= parse::MAX_NESTING
        && nodes.iter().all(|node| {
            matches!(
                node,
                Node::Var
                    | Node::VarY
                    | Node::Num(_)
                    | Node::MinusOne
                    | Node::Degree
                    | Node::AngleLiteral(_)
                    | Node::Obj(_)
                    | Node::Un(..)
                    | Node::Bin(..)
                    | Node::Apply(..)
                    | Node::Apply2(..)
                    | Node::ApplyN(..)
                    | Node::FunctionObject(_)
            )
        })
}

impl Construction {
    /// Whether this implicit equation is evaluated without polynomial coefficients.
    pub fn is_expression_implicit(&self, id: Id) -> bool {
        if let Some((local, output)) = self.tool_source(id) {
            return local.is_expression_implicit(output);
        }
        matches!(self.def(id), Def::ImplicitCurve(index) if self.implicit_curves[index as usize].1.source.residual().is_some())
    }

    /// The implicit function at (x,y). A singularity can return NaN or infinity.
    /// Explicitly undefining a curve hides it but retains its original function.
    pub fn implicit_value(&self, id: Id, x: f64, y: f64) -> Option<f64> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.implicit_value(output, x, y);
        }
        let Def::ImplicitCurve(index) = self.def(id) else {
            return None;
        };
        if let Some(sides) = self.implicit_curves[index as usize].1.source.residual() {
            return Some(CurveSurface::expression(self, sides).value(x, y));
        }
        Some(quadtree::eval_poly(x, y, self.implicit_coefficients(id)?))
    }
}

pub(crate) enum CurveSurface<'a> {
    Polynomial(Polynomial<'a>),
    Expression(Box<Residual<'a>>),
}

pub(crate) struct Residual<'a> {
    c: &'a Construction,
    sides: [&'a Entry; 2],
    meter: eval::Lists,
    /// Whether an enclosing allowance ends before the one of the trace.
    cut_short: bool,
}

impl<'a> CurveSurface<'a> {
    pub(super) fn expression(c: &'a Construction, sides: [u32; 2]) -> Self {
        // Charge every evaluation, including gradient probes, to one path budget.
        let start = eval::work_done();
        let end = start.saturating_add(TRACE_ALLOWANCE);
        let meter = eval::with_work_deadline(end, || eval::Lists::new(Vec::new()));
        Self::Expression(Box::new(Residual {
            c,
            sides: sides.map(|index| &c.exprs.entries[index as usize]),
            meter,
            cut_short: eval::deadline_from(start) < end,
        }))
    }

    /// Whether a shorter enclosing allowance stopped the trace: a later call
    /// can give more points.
    pub(super) fn exhausted(&self) -> bool {
        matches!(self, Self::Expression(r) if r.cut_short && r.meter.over())
    }
}

impl Surface for CurveSurface<'_> {
    fn factors(&self) -> usize {
        match self {
            Self::Polynomial(poly) => poly.factors(),
            Self::Expression(_) => 1,
        }
    }

    fn factor(&self, k: usize, x: f64, y: f64) -> f64 {
        match self {
            Self::Polynomial(poly) => poly.factor(k, x, y),
            Self::Expression(_) => self.value(x, y),
        }
    }

    fn value(&self, x: f64, y: f64) -> f64 {
        let r = match self {
            Self::Polynomial(poly) => return poly.value(x, y),
            Self::Expression(r) => r,
        };
        if r.meter.over() {
            return f64::NAN;
        }
        let env = eval::Env::Pair(x, y);
        let side = |entry: &Entry| {
            let mut ctx = eval::Ctx::<true>::new(r.c, entry, &env);
            ctx.meter = Some(&r.meter);
            ctx.lists = Some(&r.meter);
            ctx.fast(entry.root)
        };
        side(r.sides[0]) - side(r.sides[1])
    }

    fn gradient(&self, x: f64, y: f64) -> (f64, f64) {
        if let Self::Polynomial(poly) = self {
            return poly.gradient(x, y);
        }
        // Central differences for the adaptive trace and Newton refinement.
        let dx = x.abs().max(1.) * 1e-6;
        let dy = y.abs().max(1.) * 1e-6;
        (
            (self.value(x + dx, y) - self.value(x - dx, y)) / (2. * dx),
            (self.value(x, y + dy) - self.value(x, y - dy)) / (2. * dy),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::eval;

    // a view of 1,000 by 700 pixels
    const VIEW: [f64; 6] = [-10., 10., -7., 7., 50., 50.];

    #[test]
    fn a_short_expression_trace_budget_does_not_cache_an_incomplete_path() {
        let c = crate::script::load("g:x^2+sin(2y)=1").unwrap();
        let g = c.id("g").unwrap();
        let view = [-4., 4., -3., 3., 50., 50.];
        assert!(crate::expr::with_work_limit(3, || c.implicit_locus(g, view)).is_none());
        assert!(!c.implicit_locus(g, view).unwrap().is_empty());
    }

    #[test]
    fn waves_that_need_a_long_trace_are_drawn() {
        let c = crate::script::load("g: sin(x^2 + y^2) = cos(x y)").unwrap();
        let g = c.id("g").unwrap();
        let points = c.implicit_locus(g, VIEW).unwrap();
        let near = points
            .windows(2)
            .filter(|pair| pair[1].line_to)
            .any(|pair| (pair[0].x - 0.5).hypot(pair[0].y - 0.9261) < 0.05);
        assert!(near, "{} points", points.len());
    }

    #[test]
    fn a_curve_past_the_whole_allowance_keeps_its_points_and_is_not_traced_again() {
        let waves: Vec<String> = (1..=60).map(|k| format!("sin({k} x y)")).collect();
        let c = crate::script::load(&format!("g: {} = 1", waves.join(" + "))).unwrap();
        let g = c.id("g").unwrap();
        let start = eval::work_done();
        let first = c.implicit_locus(g, VIEW).unwrap();
        let traced = eval::work_done();
        assert!(traced - start > super::TRACE_ALLOWANCE);
        assert!(traced - start < super::TRACE_ALLOWANCE + 1_000_000);
        assert!(!first.is_empty());
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &c.implicit_locus(g, VIEW).unwrap()
        ));
        assert!(eval::work_done() - traced < 100_000);
    }
}
