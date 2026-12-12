// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectCurveCurve.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The unseeded `Intersect(curve, curve)` with the Giac backend: the CAS's
//! `Solve({x1 = x2, y1 = y2}, {t1, t2})` of `AlgoIntersectCurveCurve`.

use super::*;

/// A curve's coordinate trees and the name of its parameter.
pub(crate) struct Coordinates<'a> {
    pub(crate) x: &'a Entry,
    pub(crate) y: &'a Entry,
    pub(crate) parameter: &'a str,
}

/// The parameter pairs `(t1, t2)` Giac answers, in its order; `NaN` where
/// a value is no number. `None`: a curve has no translation here.
/// `Some(None)`: Giac failed, every point is undefined.
pub(crate) fn solve(
    c: &Construction,
    curve: &Coordinates<'_>,
    curve2: &Coordinates<'_>,
) -> Option<Option<Vec<(f64, f64)>>> {
    if !crate::expr::has_cas() {
        return None;
    }
    match geo_giac::backend() {
        geo_giac::Backend::KernelOnly => return None,
        geo_giac::Backend::Failed => return Some(None),
        geo_giac::Backend::Giac => {}
    }
    let first = curve.parameter;
    // both curves likely use `t`: the second one's becomes `t2`
    let second = if curve2.parameter == first {
        format!("{first}2")
    } else {
        curve2.parameter.to_owned()
    };
    let print = |e: &Entry, parameter: &str, out: &mut String| {
        let mut printer = Printer::new(c, Vec::new(), false);
        printer.parameter = Some(parameter);
        printer.expr(e, e.root, out)
    };
    let mut equations = String::from("{");
    for (k, (a, b)) in [(curve.x, curve2.x), (curve.y, curve2.y)]
        .into_iter()
        .enumerate()
    {
        if k > 0 {
            equations.push_str(", ");
        }
        print(a, first, &mut equations)?;
        equations.push('=');
        print(b, &second, &mut equations)?;
    }
    equations.push('}');
    let name = |p: &str| {
        if matches!(p, "x" | "y" | "z") {
            p.to_owned()
        } else {
            format!("ggbtmpvar{p}")
        }
    };
    let variables = format!("{{{}, {}}}", name(first), name(&second));
    let input = row_fill(SOLVE_2, &[&equations, &variables])?;
    let Some(raw) = evaluate_raw(&input) else {
        return Some(None);
    };
    Some(read(&raw, &name(first), &name(&second)))
}

/// The pairs of `{{t = 3/2, t2 = 1/2}, ...}`, either name first.
fn read(text: &str, first: &str, second: &str) -> Option<Vec<(f64, f64)>> {
    let Expr::List(solutions) = parse(text)? else {
        return None;
    };
    let number = |e: &Expr| value(e, f64::NAN, f64::NAN).unwrap_or(f64::NAN);
    let mut pairs = Vec::with_capacity(solutions.len());
    for solution in &solutions {
        let pair = match solution {
            Expr::List(items) if items.len() >= 2 => match (&items[0], &items[1]) {
                (Expr::Eq(a, u), Expr::Eq(b, v)) => match (&**a, &**b) {
                    (Expr::Name(a), Expr::Name(b)) if a == first && b == second => {
                        (number(u), number(v))
                    }
                    (Expr::Name(a), Expr::Name(b)) if a == second && b == first => {
                        (number(v), number(u))
                    }
                    _ => (f64::NAN, f64::NAN),
                },
                _ => (f64::NAN, f64::NAN),
            },
            _ => (f64::NAN, f64::NAN),
        };
        pairs.push(pair);
    }
    Some(pairs)
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn pairs_keep_giac_order_and_names() {
        let pairs = read(
            "{{ggbtmpvart=1,ggbtmpvars=(1/2)},{ggbtmpvars=(-√2),ggbtmpvart=(-√2)}}",
            "ggbtmpvars",
            "ggbtmpvart",
        )
        .unwrap();
        assert_eq!(pairs[0], (0.5, 1.0));
        assert_eq!(pairs[1], (-2f64.sqrt(), -2f64.sqrt()));
        assert_eq!(read("{}", "a", "b").unwrap(), Vec::new());
        // a line of solutions has a parameter in its values
        let pairs = read(
            "{{ggbtmpvars=(1/2*ggbtmpvart),ggbtmpvart=ggbtmpvart}}",
            "ggbtmpvars",
            "ggbtmpvart",
        )
        .unwrap();
        assert!(pairs[0].0.is_nan() && pairs[0].1.is_nan());
    }
}
