use super::input::{read, variables};
use super::{Poly, Rat, Slot, Work};
use crate::cas::{affine_system, real_roots, systems, Root, Roots, SystemRoots};
use crate::expr::{eval::Ctx, Node};
use crate::{Kind, Value};

pub(super) fn list<const M: bool>(
    ctx: &Ctx<'_, M>,
    equations: u32,
    op: super::Op,
    work: &mut Work<'_>,
) -> Option<(u32, u32)> {
    let super::Op::Solve {
        assignments,
        approximate,
        width,
        axes,
        system,
        plot,
    } = op
    else {
        return None;
    };
    if plot {
        // `PlotSolve` exists only with the Giac backend.
        return None;
    }
    let Node::List(start, length) = ctx.node(equations) else {
        return None;
    };
    let vars = &variables();
    let mut polynomials = Vec::with_capacity(length as usize);
    for item in start..start + length {
        let Node::Item(i) = ctx.node(item) else {
            return None;
        };
        match ctx.node(i) {
            Node::Obj(id) if ctx.c.kind(id) == Kind::List => {
                let list = ctx.c.elements(id)?;
                if list.is_empty() || list.len() > 8 {
                    return None;
                }
                for k in 0..list.len() {
                    work.spend(1)?;
                    polynomials.push(object_equation(ctx.c, list.object(k)?)?);
                }
            }
            Node::Obj(id) if matches!(ctx.c.kind(id), Kind::Line | Kind::Conic | Kind::Circle) => {
                polynomials.push(object_equation(ctx.c, id)?);
            }
            _ => polynomials.push(read(ctx.c, ctx.e, i, vars, work)?),
        }
    }
    let active = |j| {
        polynomials.iter().any(|eq| {
            eq.numerator
                .0
                .keys()
                .chain(eq.denominator.0.keys())
                .any(|p| p[j] != 0)
        })
    };
    let used = (0..3).filter(|&j| active(j)).collect::<Vec<_>>();
    if polynomials.len() == 1 && width <= 1 && used.len() <= 1 {
        let axis = used.first().copied().unwrap_or(0);
        let coordinate = if width == 1 { axes[0] } else { axis as u8 };
        let equation = polynomials.pop()?;
        let mut coefficients = dense_at(&equation.numerator, axis);
        let mut denominator = dense_at(&equation.denominator, axis);
        if approximate && denominator.len() > 1 {
            // The numeric path simplifies the equation first, so a root the
            // numerator and the denominator share survives: NSolutions(x^2/x)
            // answers {0}, while Solutions(x^2/x = 0) answers {}.
            if let Some(common) = crate::cas::polynomial_gcd(&coefficients, &denominator, work) {
                if common.len() > 1 {
                    coefficients = crate::cas::polynomial_quotient(&coefficients, &common, work)?;
                    denominator = crate::cas::polynomial_quotient(&denominator, &common, work)?;
                }
            }
        }
        if coefficients.len() == 1 {
            // At this entry point GeoGebra treats constant false equations as
            // Boolean input and reports an undefined list.
            return None;
        }
        let slots = match real_roots(&coefficients, work)? {
            Roots::All if denominator.len() > 1 => return None,
            Roots::All if assignments => vec![identity(coordinate)],
            Roots::All => vec![Slot::polynomial(Poly::variable(0))],
            Roots::Finite(roots) => roots
                .into_iter()
                .filter(|r| !is_pole(*r, &denominator))
                .map(|r| solution(ctx.c, r, assignments, approximate, coordinate))
                .collect(),
        };
        if !system || slots.is_empty() {
            return ctx.cas_slots(slots.into_iter());
        }
        let lists = ctx.lists?;
        if assignments {
            let (inner, len) = ctx.cas_slots(slots.into_iter())?;
            return ctx.cas_slots(std::iter::once(Slot::list(inner, len)));
        }
        let count = slots.len().try_into().ok()?;
        let start = lists.reserve(count)?;
        for (i, slot) in slots.into_iter().enumerate() {
            let (inner, len) = ctx.cas_slots(std::iter::once(slot))?;
            lists.set(start + i as u32, Slot::list(inner, len));
        }
        return Some((start, count));
    }
    let width = if width == 0 {
        used.last().copied().map_or(1, |j| j + 1)
    } else {
        usize::from(width)
    };
    let equations = polynomials
        .into_iter()
        .map(|polynomial| {
            polynomial.denominator.scalar()?;
            Some(polynomial.numerator.0)
        })
        .collect::<Option<Vec<_>>>()?;
    match systems(&equations, width, work)? {
        SystemRoots::Finite(mut rows) => {
            if width > 1 && rows.len() > 1 {
                order_solutions(&equations, width, &mut rows, work)?;
            }
            // NSolve extracts ggbnsans[0] from a list of solution
            // vectors before it pairs values with coordinate names.
            if assignments && approximate && system {
                rows.truncate(1);
            }
            let lists = ctx.lists?;
            let count = rows.len().try_into().ok()?;
            let start = lists.reserve(count)?;
            // NSolve returns the assignments of each finite solution in
            // coordinate order even for {y,x}. Solve and the two value
            // commands retain the requested order.
            let mut columns = [0usize, 1, 2];
            let columns = columns.get_mut(..width)?;
            if assignments && approximate {
                columns.sort_by_key(|&j| axes[j]);
            }
            for (i, roots) in rows.into_iter().enumerate() {
                if roots.len() != width {
                    return None;
                }
                let row = ctx.cas_slots(
                    columns
                        .iter()
                        .map(|&j| solution(ctx.c, roots[j], assignments, approximate, axes[j])),
                )?;
                lists.set(start + i as u32, Slot::list(row.0, row.1));
            }
            Some((start, count))
        }
        SystemRoots::Infinite => {
            let families = affine_families(&equations, width, work)?;
            let lists = ctx.lists?;
            let count = families.len().try_into().ok()?;
            let start = lists.reserve(count)?;
            for (i, coordinates) in families.into_iter().enumerate() {
                let free = coordinates
                    .iter()
                    .rposition(|p| p == &[Rat::ZERO, Rat::ONE])?;
                let row = ctx.cas_slots(coordinates.into_iter().enumerate().map(|(j, p)| {
                    if assignments {
                        affine_assignment(j, free, axes, &p)
                    } else if p.len() == 1 {
                        Slot::number(p[0].to_f64())
                    } else {
                        Slot::polynomial(Poly::dense(&p))
                    }
                }))?;
                lists.set(start + i as u32, Slot::list(row.0, row.1));
            }
            Some((start, count))
        }
    }
}

/// Order the output of the algebra-view commands separately from the
/// canonical tuples used by the geometry algorithms. Independent
/// equations contribute their solutions in input order. For coupled
/// systems the last requested coordinate is resolved first. In an
/// even equation such as y² = x + a the two signs of y stay together.
fn order_solutions(
    equations: &[std::collections::BTreeMap<[u8; 3], Rat>],
    width: usize,
    rows: &mut [Vec<Root>],
    work: &mut Work<'_>,
) -> Option<()> {
    let levels = rows.len().checked_ilog2().unwrap_or(0) as usize + 1;
    work.spend(width * rows.len() * levels)?;
    let mut order = Vec::with_capacity(width);
    let mut independent = true;
    let mut even = [true; 3];
    let mut mixed = [false; 3];
    for equation in equations {
        work.spend(width * equation.len())?;
        let mut active = [false; 3];
        for power in equation.keys() {
            for j in 0..width {
                active[j] |= power[j] != 0;
                even[j] &= power[j] % 2 == 0;
            }
        }
        if active.iter().filter(|&&v| v).count() > 1 {
            independent = false;
            for j in 0..width {
                mixed[j] |= active[j];
            }
        }
        for (j, &used) in active.iter().enumerate() {
            if used && !order.contains(&j) {
                order.push(j);
            }
        }
    }
    if !independent {
        order = (0..width).rev().collect();
        order.sort_by_key(|&j| !(even[j] && mixed[j]));
    }
    rows.sort_by(|a, b| {
        order
            .iter()
            .map(|&j| {
                let (r, s) = (a[j], b[j]);
                let (x, y) = (r.value(), s.value());
                let pair = even[j] && mixed[j];
                // A factored zero comes first. Rational factors precede
                // quadratic factors, with the positive branch first.
                (x != 0.0)
                    .cmp(&(y != 0.0))
                    .then_with(|| {
                        matches!(s, Root::Rational(_)).cmp(&matches!(r, Root::Rational(_)))
                    })
                    .then_with(|| {
                        if pair {
                            y.abs().total_cmp(&x.abs())
                        } else {
                            std::cmp::Ordering::Equal
                        }
                    })
                    .then_with(|| y.total_cmp(&x))
            })
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Some(())
}

fn affine_families(
    equations: &[std::collections::BTreeMap<[u8; 3], Rat>],
    width: usize,
    work: &mut Work<'_>,
) -> Option<Vec<Vec<Vec<Rat>>>> {
    if let Some(family) = affine_system(equations, width, work) {
        return Some(vec![family]);
    }
    // One product equation is the union of the equations of its factors.
    // Each branch must be representable, since a partial union loses roots.
    let [equation] = equations else {
        return None;
    };
    let (_, factors) = crate::cas::factor_poly(&Poly(equation.clone()), work)?;
    let mut families: Vec<_> = factors
        .into_iter()
        .map(|(factor, _)| affine_system(&[factor.0], width, work))
        .collect::<Option<_>>()?;
    let key = |coordinate: &[Rat]| {
        let slope = coordinate.get(1).map_or(0.0, |r| r.to_f64());
        (
            coordinate.len(),
            coordinate[0].to_f64() - 8.0 * slope,
            slope,
        )
    };
    families.sort_by(|a, b| {
        a.iter()
            .zip(b)
            .find_map(|(u, v)| {
                let (rank_u, value_u, slope_u) = key(u);
                let (rank_v, value_v, slope_v) = key(v);
                let cmp = rank_u
                    .cmp(&rank_v)
                    .then_with(|| value_u.total_cmp(&value_v))
                    .then_with(|| slope_u.total_cmp(&slope_v));
                cmp.is_ne().then_some(cmp)
            })
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Some(families)
}

fn object_equation(c: &crate::Construction, id: crate::Id) -> Option<crate::cas::Quotient> {
    match c.kind(id) {
        Kind::Line => {
            let Value::Line { a, b, c } = c.value(id) else {
                return None;
            };
            as_equation(&[([1, 0, 0], a), ([0, 1, 0], b), ([0, 0, 0], c)])
        }
        Kind::Conic | Kind::Circle => {
            let [xx, yy, c, xy, x, y] = c.conic(id)?.matrix;
            as_equation(&[
                ([2, 0, 0], xx),
                ([0, 2, 0], yy),
                ([0, 0, 0], c),
                ([1, 1, 0], 2.0 * xy),
                ([1, 0, 0], 2.0 * x),
                ([0, 1, 0], 2.0 * y),
            ])
        }
        _ => None,
    }
}

fn as_equation(terms: &[([u8; 3], f64)]) -> Option<crate::cas::Quotient> {
    let coefficients = terms
        .iter()
        .filter(|(_, v)| *v != 0.0)
        .map(|&(p, v)| Some((p, Rat::from_value(v)?)))
        .collect::<Option<_>>()?;
    Some(crate::cas::Quotient::polynomial(Poly(coefficients)))
}

pub(super) fn dense_at(poly: &Poly, index: usize) -> Vec<Rat> {
    let len = poly
        .0
        .keys()
        .map(|p| p[index])
        .max()
        .map_or(0, |degree| usize::from(degree) + 1);
    let mut dense = vec![Rat::ZERO; len];
    for (power, &coefficient) in &poly.0 {
        dense[usize::from(power[index])] = coefficient;
    }
    dense
}

pub(super) fn is_pole(root: Root, denominator: &[Rat]) -> bool {
    if denominator.len() <= 1 {
        return denominator.is_empty();
    }
    if let Root::Rational(r) = root {
        if let Some(value) = denominator
            .iter()
            .rev()
            .try_fold(Rat::ZERO, |v, &c| v.mul(r)?.add(c))
        {
            return value == Rat::ZERO;
        }
    }
    let x = root.value();
    let horner = |(v, m): (f64, f64), c: &Rat, x: f64| {
        (v.mul_add(x, c.to_f64()), m * x.abs() + c.to_f64().abs())
    };
    let (value, magnitude) = if x.abs() > 1.0 {
        denominator
            .iter()
            .fold((0.0, 0.0), |p, c| horner(p, c, x.recip()))
    } else {
        denominator
            .iter()
            .rev()
            .fold((0.0, 0.0), |p, c| horner(p, c, x))
    };
    value.abs() <= magnitude * (16.0 * f64::EPSILON)
}

fn identity(axis: u8) -> Slot {
    let variable = ["x", "y", "z", "t"][usize::from(axis)];
    Slot::undefined(Kind::Line).with_symbolic(format!("{variable} = {variable}"))
}

fn affine_assignment(j: usize, free: usize, axes: [u8; 3], coefficients: &[Rat]) -> Slot {
    if j == free {
        return identity(axes[j]);
    }
    if axes[j] > 1 || axes[free] > 1 {
        return Slot::undefined(Kind::Line);
    }
    let value = coefficients[0].to_f64();
    let scale = coefficients.get(1).map_or(0.0, |r| r.to_f64());
    let (a, b) = if axes[j] == 0 {
        (1.0, -scale)
    } else {
        (-scale, 1.0)
    };
    Slot::line(Value::Line { a, b, c: -value })
}

/// In the 2D kernel a solved equation z = k is a function of x and y.
/// Keep a tree so Element, list copies and ordinary samples all read k.
pub(super) fn horizontal_plane(c: &crate::Construction, value: f64) -> Option<Slot> {
    if !value.is_finite() || !crate::expr::reserve_work(2) {
        return None;
    }
    let mut builder = crate::expr::equation::Builder::empty();
    let height = builder.push(Node::Num(value));
    let root = builder.push(Node::SystemFunction(2, height));
    let expression = builder.finish(c, root).ok()?;
    Some(Slot::function_copy(crate::expr::function_entry(
        c, expression,
    )))
}

fn solution(
    c: &crate::Construction,
    root: Root,
    assignment: bool,
    approximate: bool,
    axis: u8,
) -> Slot {
    let value = root.value();
    if assignment && axis == 2 {
        return horizontal_plane(c, value).unwrap_or_else(|| Slot::undefined(Kind::FunctionNVar));
    }
    if assignment && axis > 1 {
        return Slot::undefined(Kind::Line);
    }
    let slot = if assignment {
        let (a, b) = if axis == 0 { (1.0, 0.0) } else { (0.0, 1.0) };
        Slot::line(Value::Line { a, b, c: -value })
    } else {
        Slot::number(value)
    };
    let text = if approximate { None } else { exact(root) };
    if let Some(text) = text {
        slot.with_symbolic(if assignment {
            let variable = if axis == 0 { "x" } else { "y" };
            format!("{variable} = {text}")
        } else {
            text
        })
    } else {
        slot
    }
}

pub(super) fn exact(root: Root) -> Option<String> {
    let rational = super::functional::print_value;
    let power = |value: String, degree| {
        if degree == 2 {
            format!("sqrt({value})")
        } else {
            format!("({value})^(1/{degree})")
        }
    };
    let affine =
        |offset, scale, value| format!("{} + {}*{value}", rational(offset), rational(scale));
    match root {
        Root::Rational(value) => Some(rational(value)),
        Root::Radical {
            offset,
            scale,
            radicand,
            degree,
            ..
        } => Some(affine(offset, scale, power(rational(radicand), degree))),
        Root::NestedRadical {
            offset,
            scale,
            radicand_offset,
            radicand_scale,
            radicand,
            degree,
            ..
        } => {
            let radicand = affine(
                radicand_offset,
                radicand_scale,
                power(rational(radicand), 2),
            );
            Some(affine(offset, scale, power(radicand, degree)))
        }
        Root::Numeric(_) => None,
    }
}
