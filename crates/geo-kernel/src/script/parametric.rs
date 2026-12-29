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

/// `X = P + (sin(3t), t)`: a point expression in the one free name of the
/// right side (`ParametricProcessor.cartesianCurve`). `None` for a line and a
/// conic, which are no curves.
pub(crate) fn equation_curve(c: &mut Construction, name: &str, rhs: &str) -> Option<Id> {
    let (parameter, [from, to]) = curve_arguments(c, rhs)?;
    let checkpoint = c.checkpoint();
    let [x, y] = ["x", "y"].map(|coordinate| format!("{coordinate}({rhs})"));
    let id = define_cartesian_curve(c, name, &[&x, &y, &parameter, from, to]).ok()?;
    let Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) = c.def(id) else {
        unreachable!("Cartesian curve definition")
    };
    if expr::parametric::has_special_form(c, coordinates.map(|id| Id(id as usize))) {
        c.discard_since(checkpoint);
        return None;
    }
    Some(id)
}

/// What a definition in one free name is in the journal
/// (`ParametricProcessor.checkParametricEquation`): the `Curve` command for a
/// curve, which the reference keeps and saves, and `label: X = ...` for a line
/// or a conic. The free name of `g = P + t v` is `t`; in `X = P + s v`, which
/// has no label, it is any name. `None` for a line that says it already and
/// for one that defines something else.
pub fn parametric_definition(c: &mut Construction, line: &str) -> Option<String> {
    let equation = line.split_once(':').and_then(|(label, equation)| {
        let (left, rhs) = equation.split_once('=')?;
        (left.trim() == "X").then_some((label.trim(), rhs.trim()))
    });
    let is_equation = equation.is_some();
    let (label, rhs) = match equation {
        Some((label, rhs)) => (Some(label), rhs),
        None => {
            let (name, rhs) = line.split_once('=')?;
            let (name, rhs) = (name.trim(), rhs.trim());
            let is_x = name == "X";
            if is_x && c.id(name).is_some()
                || !super::is_variable(name)
                || matches!(name, "x" | "y" | "z")
            {
                return None;
            }
            ((!is_x).then_some(name), rhs)
        }
    };
    let (parameter, [from, to]) = curve_arguments(c, rhs)?;
    let is_named = label.is_some() && !is_equation;
    if is_named && parameter != "t" {
        return None;
    }
    let checkpoint = c.checkpoint();
    let name = format!("\0arg{}", c.len());
    let special = expr::equation::parametric_line(c, Some(&name), rhs)
        .or_else(|| expr::parametric_conic::define(c, &name, rhs))
        .map(|made| made.is_ok());
    let curve = special.is_none() && equation_curve(c, &name, rhs).is_some();
    c.discard_since(checkpoint);
    let is_pair = rhs
        .strip_prefix('(')
        .and_then(|rhs| rhs.strip_suffix(')'))
        .and_then(split_arguments)
        .is_some_and(|coordinates| coordinates.len() == 2);
    let curve = curve.then(|| format!("Curve({rhs}, {parameter}, {from}, {to})"));
    match (label, curve) {
        // `free_curve` makes the curve of a pair
        (Some(_), Some(_)) if is_named && is_pair => None,
        (Some(label), Some(curve)) => Some(format!("{label} = {curve}")),
        (None, Some(curve)) => Some(curve),
        (_, None) if is_equation || special != Some(true) => None,
        (Some(label), None) => Some(format!("{label}: X = {rhs}")),
        (None, None) => {
            let label = (1..)
                .map(|k| format!("eq{k}"))
                .find(|name| c.resolve_label(name).is_none())?;
            Some(format!("{label}: X = {rhs}"))
        }
    }
}

fn curve_arguments(c: &Construction, rhs: &str) -> Option<(String, [&'static str; 2])> {
    let parameter = expr::equation::free_parameter(c, rhs)?;
    let periodic = tokens(rhs).ok()?.into_iter().any(|token| {
        matches!(token.tok, Tok::Name { text, call: true }
            if matches!(text.as_str(), "sin" | "cos" | "tan" | "cot" | "sec" | "csc"))
    });
    let bounds = if periodic {
        ["0", "2*pi"]
    } else {
        ["-10", "10"]
    };
    Some((parameter, bounds))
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
