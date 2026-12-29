//! `X = P + (2 cos(t), 3 sin(t))` and `X = (t^2, 2t)`: the conics that
//! `ParametricProcessor.processParametricFunction` (112919f) makes of a point
//! expression in one free name.

use super::equation::{add, coefficients, vector_coordinates, Builder};
use super::{parse, Bin, Node, Ty, Un};
use crate::kernel::EquationForm;
use crate::{Construction, Id};

/// The most levels of a side that are looked at for its coefficients.
const MAX_DEPTH: usize = 256;

fn plus(b: &mut Builder, sum: &mut Option<u32>, term: u32) {
    *sum = Some(match *sum {
        Some(sum) => b.push(Node::Bin(Bin::Add, term, sum)),
        None => term,
    });
}

/// `AlgebraProcessor.getTrigCoeffs`: the coefficients of 1, sin, cos, sinh
/// and cosh of the parameter in the tree `i`.
fn trigonometric(
    c: &Construction,
    b: &mut Builder,
    i: u32,
    scale: u32,
    out: &mut [Option<u32>; 5],
    depth: usize,
) -> Option<()> {
    let depth = depth.checked_sub(1)?;
    match b.node(i) {
        Node::Bin(op @ (Bin::Add | Bin::Sub), p, q) => {
            trigonometric(c, b, p, scale, out, depth)?;
            let scale = match op {
                Bin::Sub => {
                    let minus = b.push(Node::Num(-1.0));
                    b.multiply(scale, minus)
                }
                _ => scale,
            };
            trigonometric(c, b, q, scale, out, depth)?;
        }
        Node::Bin(Bin::Mul, p, q) if !b.contains_var(c, p) => {
            let scale = b.multiply(scale, p);
            trigonometric(c, b, q, scale, out, depth)?;
        }
        Node::Bin(Bin::Mul, p, q) if !b.contains_var(c, q) => {
            let scale = b.multiply(scale, q);
            trigonometric(c, b, p, scale, out, depth)?;
        }
        Node::Un(function, argument) if b.node(argument) == Node::Var => {
            let k = match function {
                Un::Sin => 1,
                Un::Cos => 2,
                Un::Sinh => 3,
                Un::Cosh => 4,
                _ => return None,
            };
            plus(b, &mut out[k], scale);
        }
        Node::Num(_) | Node::MinusOne | Node::Degree | Node::AngleLiteral(_) | Node::Obj(_) => {
            let term = b.multiply(i, scale);
            plus(b, &mut out[0], term);
        }
        _ => return None,
    }
    let circular = out[1].is_some() || out[2].is_some();
    let hyperbolic = out[3].is_some() || out[4].is_some();
    (!(circular && hyperbolic)).then_some(())
}

/// `AlgebraProcessor.getPolyCoeffs` up to the degree 2.
fn polynomial(
    c: &Construction,
    b: &mut Builder,
    i: u32,
    scale: u32,
    out: &mut [Option<u32>; 3],
    depth: usize,
) -> Option<usize> {
    let depth = depth.checked_sub(1)?;
    if !b.contains_var(c, i) {
        let term = b.multiply(scale, i);
        plus(b, &mut out[0], term);
        return Some(0);
    }
    let linear = |b: &mut Builder, i: u32| {
        let one = b.push(Node::Num(1.0));
        let mut out = [None; 3];
        (polynomial(c, b, i, one, &mut out, depth)? == 1).then_some(())?;
        let zero = b.push(Node::Num(0.0));
        Some([out[0].unwrap_or(zero), out[1].unwrap_or(zero)])
    };
    match b.node(i) {
        Node::Var => {
            plus(b, &mut out[1], scale);
            Some(1)
        }
        Node::Bin(op @ (Bin::Add | Bin::Sub), p, q) => {
            let left = polynomial(c, b, p, scale, out, depth)?;
            let scale = match op {
                Bin::Sub => {
                    let minus = b.push(Node::Num(-1.0));
                    b.multiply(scale, minus)
                }
                _ => scale,
            };
            Some(left.max(polynomial(c, b, q, scale, out, depth)?))
        }
        Node::Bin(Bin::Mul, p, q) if !b.contains_var(c, p) => {
            let scale = b.multiply(scale, p);
            polynomial(c, b, q, scale, out, depth)
        }
        Node::Bin(Bin::Mul, p, q) if !b.contains_var(c, q) => {
            let scale = b.multiply(scale, q);
            polynomial(c, b, p, scale, out, depth)
        }
        Node::Bin(Bin::Mul, p, q) => {
            let [p0, p1] = linear(b, p)?;
            let [q0, q1] = linear(b, q)?;
            for (k, x, y) in [(0, p0, q0), (1, p1, q0), (1, p0, q1), (2, p1, q1)] {
                let product = b.multiply(x, y);
                let term = b.multiply(scale, product);
                plus(b, &mut out[k], term);
            }
            Some(2)
        }
        Node::Bin(Bin::Pow, p, q) if b.node(q) == Node::Num(2.0) => {
            let [p0, p1] = linear(b, p)?;
            let two = b.push(Node::Num(2.0));
            let double = b.multiply(p1, two);
            for (k, x, y) in [(0, p0, p0), (1, double, p0), (2, p1, p1)] {
                let product = b.multiply(x, y);
                let term = b.multiply(product, scale);
                plus(b, &mut out[k], term);
            }
            Some(2)
        }
        _ => None,
    }
}

/// The degree of the tree `i` in the parameter, or `None` for one that
/// `getPolyCoeffs` does not take.
pub(super) fn degree(c: &Construction, b: &mut Builder, i: u32) -> Option<usize> {
    let one = b.push(Node::Num(1.0));
    polynomial(c, b, i, one, &mut [None; 3], MAX_DEPTH)
}

/// The two sides of the equation in `x` and `y`.
fn trigonometric_equation(b: &mut Builder, x: [u32; 5], y: [u32; 5], circular: bool) -> [u32; 2] {
    let (first, op) = if circular {
        (1, Bin::Add)
    } else {
        (3, Bin::Sub)
    };
    let [a, b_, c, d] = [x[first], x[first + 1], y[first], y[first + 1]];
    let [px, py] = [Node::Var, Node::VarY].map(|v| b.push(v));
    let dx = b.push(Node::Bin(Bin::Sub, px, x[0]));
    let dy = b.push(Node::Bin(Bin::Sub, py, y[0]));
    let sum = |b: &mut Builder, op, p: [u32; 2], q: [u32; 2]| {
        let p = b.multiply(p[0], p[1]);
        let q = b.multiply(q[0], q[1]);
        b.push(Node::Bin(op, p, q))
    };
    let squares = sum(b, op, [c, c], [d, d]);
    let products = sum(b, op, [c, a], [d, b_]);
    let others = sum(b, op, [a, a], [b_, b_]);
    let minus_two = b.push(Node::Num(-2.0));
    let products = b.multiply(products, minus_two);
    let term = |b: &mut Builder, factor, p, q| {
        let factor = b.push(Node::Bin(Bin::Mul, factor, p));
        b.push(Node::Bin(Bin::Mul, factor, q))
    };
    let xx = term(b, squares, dx, dx);
    let xy = term(b, products, dx, dy);
    let yy = term(b, others, dy, dy);
    let left = b.push(Node::Bin(Bin::Add, xx, xy));
    let left = b.push(Node::Bin(Bin::Add, left, yy));
    // a^2 d^2 + b^2 c^2 - 2 a b c d
    let root = sum(b, Bin::Sub, [a, d], [b_, c]);
    let right = b.multiply(root, root);
    [left, right]
}

fn parabola_equation(b: &mut Builder, x: [u32; 3], y: [u32; 3]) -> [u32; 2] {
    fn times(b: &mut Builder, p: u32, q: u32) -> u32 {
        b.push(Node::Bin(Bin::Mul, p, q))
    }
    fn sum(b: &mut Builder, op: Bin, p: u32, q: u32) -> u32 {
        b.push(Node::Bin(op, p, q))
    }
    let [px, py] = [Node::Var, Node::VarY].map(|v| b.push(v));
    // t = d_2 x - a_2 y + a_2 y_0 - d_2 x_0, d = a_1 d_2 - d_1 a_2
    let (xy2, yx2) = (times(b, px, y[2]), times(b, py, x[2]));
    let (c0, c1) = (b.multiply(x[2], y[0]), b.multiply(y[2], x[0]));
    let t = sum(b, Bin::Sub, xy2, yx2);
    let t = sum(b, Bin::Add, t, c0);
    let t = sum(b, Bin::Sub, t, c1);
    let (p, q) = (b.multiply(x[1], y[2]), b.multiply(y[1], x[2]));
    let d = sum(b, Bin::Sub, p, q);
    let dd = b.multiply(d, d);
    let weighted = |b: &mut Builder, p: [u32; 2]| {
        let p0 = times(b, p[0], y[2]);
        let p1 = times(b, p[1], x[2]);
        b.push(Node::Bin(Bin::Add, p0, p1))
    };
    let position = weighted(b, [py, px]);
    let left = times(b, dd, position);
    let squares = weighted(b, [y[2], x[2]]);
    let mixed = weighted(b, [y[1], x[1]]);
    let constant = weighted(b, [y[0], x[0]]);
    let tt = times(b, t, t);
    let first = times(b, tt, squares);
    let second = times(b, t, mixed);
    let second = times(b, second, d);
    let third = b.multiply(dd, constant);
    let right = sum(b, Bin::Add, first, second);
    let right = sum(b, Bin::Add, right, third);
    [left, right]
}

/// The conic `label: X = rhs` in the parameter, or `None` when the
/// coordinates have no such form.
pub(crate) fn define(c: &mut Construction, label: &str, rhs: &str) -> Option<Result<Id, String>> {
    let parameter = super::equation::free_parameter(c, rhs)?;
    let side = parse::parse_variable(c, rhs, &parameter).ok()?;
    if !side.uses_var || side.tys[side.root as usize] != Ty::Vec {
        return None;
    }
    let mut b = Builder::of_sides(&side);
    let [x, y] = vector_coordinates(c, &mut b, &side.tys, side.root)?;
    let one = b.push(Node::Num(1.0));
    let zero = b.push(Node::Num(0.0));
    let (mut tx, mut ty) = ([None; 5], [None; 5]);
    let trigonometry = trigonometric(c, &mut b, x, one, &mut tx, MAX_DEPTH)
        .and_then(|()| trigonometric(c, &mut b, y, one, &mut ty, MAX_DEPTH));
    let sides = if trigonometry.is_some() {
        let circular = tx[1].is_some() || tx[2].is_some();
        let coefficients = |k: [Option<u32>; 5]| k.map(|k| k.unwrap_or(zero));
        trigonometric_equation(&mut b, coefficients(tx), coefficients(ty), circular)
    } else {
        let (mut px, mut py) = ([None; 3], [None; 3]);
        let degree = polynomial(c, &mut b, x, one, &mut px, MAX_DEPTH)?
            .max(polynomial(c, &mut b, y, one, &mut py, MAX_DEPTH)?);
        if degree != 2 {
            return None;
        }
        let coefficients = |k: [Option<u32>; 3]| k.map(|k| k.unwrap_or(zero));
        parabola_equation(&mut b, coefficients(px), coefficients(py))
    };
    let poly = b.normal(c, sides).ok()?;
    let terms = [(2, 0), (1, 1), (0, 2), (1, 0), (0, 1), (0, 0)];
    if poly.degree() > 2 {
        return None;
    }
    Some(coefficients(c, &mut b, &poly, &terms).and_then(|coeffs| {
        let id = add(
            c,
            label,
            true,
            coeffs,
            [side.clone(), side],
            Some(&parameter),
        )
        .map_err(|e| e.to_string())?;
        // `GeoConicND.setToParametricForm`
        c.set_equation_form(id, EquationForm::Parametric(parameter))
            .map_err(|e| e.to_string())?;
        Ok(id)
    }))
}
