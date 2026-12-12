// Based on GeoGebra's ParametricProcessor and AlgebraProcessor at
// 112919f2d450ec7430a5cd3b65dba226fdc43b74, licensed under EUPL 1.2.

use super::{define_cartesian_curve, split_arguments, split_call};
use crate::algo::measure::MeasureDef;
use crate::expr;
use crate::expr::lex::{tokens, Tok};
use crate::{Construction, Def, Id, Kind};

/// ParametricProcessor.processParametricFunction takes a list's label
/// from the expression, which carries no label for a function definition.
/// Only a replacement must keep its target (AlgebraProcessor.processReplace).
pub(super) fn range_curves(
    c: &mut Construction,
    target: Option<&str>,
    rhs: &str,
    parameter: &str,
) -> Option<Result<Id, String>> {
    let args = split_arguments(rhs.strip_prefix('(')?.strip_suffix(')')?)?;
    let [x, y] = args.as_slice() else { return None };
    let generated;
    let name = match target {
        Some(name) => name,
        None => {
            // GeoElement.getDefaultLabel and LabelManager.getNextNumberedLabel.
            let mut n = c.label_hint("N:l").max(1);
            loop {
                let candidate = format!("l{n}");
                if c.resolve_label(&candidate).is_none() {
                    c.set_label_hint("N:l", n);
                    generated = candidate;
                    break &generated;
                }
                n += 1;
            }
        }
    };
    expr::range_functions::curves(c, name, parameter, x, y)
}

/// A point expression in the free parameter becomes a Cartesian curve
/// when neither a straight line nor a conic describes it.
pub(super) fn free_curve(c: &mut Construction, name: &str, rhs: &str) -> Option<Id> {
    if c.id("t").is_some() {
        return None;
    }
    let args = split_arguments(rhs.strip_prefix('(')?.strip_suffix(')')?)?;
    let [x, y] = args.as_slice() else { return None };
    let has_t = |text| {
        tokens(text).is_ok_and(|tokens| {
            tokens
                .into_iter()
                .any(|token| matches!(token.tok, Tok::Name { text, call: false } if text == "t"))
        })
    };
    if !has_t(x) && !has_t(y) {
        return None;
    }
    if let Some(result) = expr::range_functions::curves(c, name, "t", x, y) {
        return result.ok();
    }
    let periodic = tokens(x).ok()?.into_iter().any(|token| {
        matches!(token.tok, Tok::Name { text, call: true }
            if matches!(text.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc"))
    });
    let bounds = if periodic {
        ["0", "2*pi"]
    } else {
        ["-10", "10"]
    };
    let checkpoint = c.checkpoint();
    let id = define_cartesian_curve(c, name, &[x, y, "t", bounds[0], bounds[1]]).ok()?;
    let Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) = c.def(id) else {
        unreachable!("Cartesian curve definition")
    };
    if expr::parametric::has_special_form(c, coordinates.map(|id| Id(id as usize))) {
        c.discard_since(checkpoint);
        return None;
    }
    Some(id)
}

/// `x(curve)` or `y(curve)` is a function in the curve's parameter,
/// even beyond the interval where the curve is drawn.
pub(super) fn coordinate_function(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Id, String>> {
    let (coordinate @ ("x" | "y"), args) = split_call(rhs)? else {
        return None;
    };
    let [source] = args.as_slice() else {
        return None;
    };
    let id = c.id(source)?;
    if c.kind(id) != Kind::Curve {
        return None;
    }
    let parameter = c.curve_parameter(id).unwrap_or("t").to_owned();
    let expression = format!("{coordinate}({source}({parameter}))");
    Some(expr::define_function(c, name, &expression, &parameter))
}
