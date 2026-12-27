// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/cas/giac/Ggb2giac.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/cas/AlgoIntegralDefinite.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Symbolic calculus on a function with live numeric parameters.

use super::{evaluate_raw, function, numeric_number, parse, row_fill, Printer};
use crate::expr::{self, parse::Parsed, Entry, Node, Un};
use crate::Construction;

const DERIVATIVE: &str = "regroup(regroup(when(%2==1,diff(%0,%1),diff(%0,%1,%2))))";
const INTEGRAL: &str = "regroup(integrate(when((%0)[0]==equal&&(%0)[1]=='y',(%0)[2],%0),%1))";

fn supports(e: &Entry) -> bool {
    expr::has_cas()
        && crate::giac_backend_active()
        && e.nodes
            .iter()
            .any(|node| matches!(node, Node::Un(Un::FractionalPart, _)))
}

/// Ggb2giac.Derivative.3 or Integral.2 after the polynomial path.
/// Retain the coefficient objects through a bounded table of names. A
/// result can never introduce a new dependency from its printed text.
pub(crate) fn symbolic(c: &Construction, entry: &Entry, order: Option<u32>) -> Option<Parsed> {
    if !supports(entry) {
        return None;
    }
    let parents = expr::entry_parents(entry);
    let mut printer = Printer::new(c, Vec::new(), false);
    printer.coefficients = Some(parents);
    let mut body = String::new();
    printer.expr(entry, entry.root, &mut body)?;
    let input = match order {
        Some(n) => row_fill(DERIVATIVE, &[&body, "x", &n.to_string()])?,
        None => row_fill(INTEGRAL, &[&body, "x"])?,
    };
    let answer = parse(&evaluate_raw(&input)?)?;
    function::read(c, &answer, |name| {
        if order.is_none()
            && name
                .strip_prefix("c_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            // The additive arbitrary constant starts at zero.
            return Some(Node::Num(0.));
        }
        let index = name.strip_prefix("ggbtmpvarp")?.parse::<usize>().ok()?;
        parents.get(index).copied().map(Node::Obj)
    })
}

/// AlgoIntegralDefinite.computeSpecial asks for the numerical CAS value
/// across a discontinuity. Here the coefficients *do* take their values.
pub(crate) fn definite(c: &Construction, entry: &Entry, a: f64, b: f64) -> Option<f64> {
    if !supports(entry) {
        return None;
    }
    let printer = Printer::new(c, Vec::new(), false);
    let mut body = String::new();
    printer.expr(entry, entry.root, &mut body)?;
    let (mut lower, mut upper) = (String::new(), String::new());
    numeric_number(a, &mut lower);
    numeric_number(b, &mut upper);
    let input = row_fill("evalf(integrate(%0,x,%1,%2))", &[&body, &lower, &upper])?;
    let raw = evaluate_raw(&input)?;
    let first = raw
        .strip_prefix('{')
        .and_then(|s| s.split_once(','))
        .map_or(raw.as_str(), |(n, _)| n);
    first.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}
