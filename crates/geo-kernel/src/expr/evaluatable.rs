//! Lines, rays, segments and conics as functions of `x` (`GeoEvaluatable`):
//! `s(2)` is the `y` of the carrier line of `s` at 2, not a product with the
//! length of `s`.

use super::math::is_zero;
use super::{equation, Bin, Entry, Node};
use crate::{Construction, Id, Kind};

/// Whether a call of an object of this kind reads its graph. One that is no
/// graph of a function (a circle, an arc, a vertical line) has no value then.
pub(crate) fn is_evaluatable(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Line
            | Kind::Ray
            | Kind::Segment
            | Kind::Circle
            | Kind::Conic
            | Kind::Arc
            | Kind::Sector
    )
}

/// The typed right side of `y = f(x)` (`GeoLine.definitionAsFunction`), which
/// takes the place of the coefficients inside a function.
pub(crate) fn typed_body(c: &Construction, id: Id) -> Option<&Entry> {
    match c.kind(id) {
        Kind::Line => equation::line_function_entry(c, id),
        Kind::Conic => equation::conic_function_entry(c, id),
        _ => None,
    }
    .filter(|_| c.value(id).is_defined())
}

/// The coefficients of 1, `x` and `x²` (`getFunction` of `GeoLine` and of
/// `GeoConic`), infinite for a vertical line. `None` for a conic that is no
/// graph of a function.
pub(crate) fn coefficients(c: &Construction, id: Id) -> Option<[f64; 3]> {
    match c.kind(id) {
        Kind::Line | Kind::Ray | Kind::Segment => {
            let (a, b, z) = c.raw_carrier(id)?;
            Some([-z / b, -a / b, 0.0])
        }
        Kind::Conic => {
            let [xx, yy, constant, xy, x, y] = c.conic(id)?.matrix;
            if !is_zero(xy) || !is_zero(yy) || is_zero(y) {
                return None;
            }
            let divisor = -2.0 * y;
            Some([constant / divisor, 2.0 * x / divisor, xx / divisor])
        }
        _ => None,
    }
}

/// The finite [`coefficients`].
pub(crate) fn polynomial(c: &Construction, id: Id) -> Option<[f64; 3]> {
    coefficients(c, id).filter(|values| values.iter().all(|value| value.is_finite()))
}

/// Whether a call of the object leaves a function undefined
/// (`AlgoDependentFunction.isInputElemInvalid`).
pub(crate) fn is_no_graph(c: &Construction, id: Id) -> bool {
    matches!(
        c.kind(id),
        Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector
    ) && coefficients(c, id).is_none()
}

/// The tree of [`coefficients`] at the node `argument`; a missing value
/// without a graph.
pub(crate) fn tree(
    c: &Construction,
    id: Id,
    argument: u32,
    mut push: impl FnMut(Node) -> u32,
) -> u32 {
    let Some(coefficients) = coefficients(c, id) else {
        return push(Node::Num(f64::NAN));
    };
    let mut sum = None;
    for (power, &factor) in coefficients.iter().enumerate().rev() {
        if factor == 0.0 {
            continue;
        }
        let mut term = push(Node::Num(factor));
        if power > 0 {
            let mut base = argument;
            if power > 1 {
                let exponent = push(Node::Num(power as f64));
                base = push(Node::Bin(Bin::Pow, base, exponent));
            }
            term = push(Node::Bin(Bin::Mul, term, base));
        }
        sum = Some(match sum {
            Some(sum) => push(Node::Bin(Bin::Add, sum, term)),
            None => term,
        });
    }
    sum.unwrap_or_else(|| push(Node::Num(0.0)))
}
