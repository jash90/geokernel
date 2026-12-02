// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdOneListFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CommandProcessor.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Separate arguments a one-list command reads as one list
//! (`CommandProcessor.wrapInList`, `wrapFreehandFunctionArgInList`).

use super::{argument_is_vector, parse, Node, Ty};
use crate::{Construction, Id, Kind};

/// The points `wrapFreehandFunctionArgInList` makes of the freehand function
/// `id`: the first two cells of its list are the start and the end, the
/// others the values at even steps between them. The points are free, so a
/// command reading them keeps the values of the moment it ran.
pub(crate) fn freehand_samples(c: &Construction, id: Id) -> Option<Vec<(f64, f64)>> {
    let list = crate::algo::calculus::freehand_list(c, id)?;
    let cells = c.elements(list)?;
    let cell = |k: usize| cells.numeric_cell(k).unwrap_or(f64::NAN);
    let size = cells.len().checked_sub(2)?;
    let (start, end) = (cell(0), cell(1));
    let step = (end - start) / (size as f64 - 1.0);
    Some(
        (0..size)
            .map(|i| (start + i as f64 * step, cell(2 + i)))
            .collect(),
    )
}

/// The class `wrapInList` checks of an argument: `Some(true)` for a point
/// (`GeoClass.POINT`, not a vector), `Some(false)` for a plain number
/// (`GeoClass.NUMERIC`: no angle and no other object with a number value).
pub(crate) fn wrap_class(c: &Construction, text: &str) -> Option<bool> {
    let parsed = parse::parse_argument(c, text).ok()?;
    if parsed.uses_var {
        return None;
    }
    match parsed.tys[parsed.root as usize] {
        Ty::Complex => Some(true),
        Ty::Vec => (!argument_is_vector(c, &parsed)).then_some(true),
        Ty::Num(dimension) if dimension != 1 => {
            let object = match parsed.nodes[parsed.root as usize] {
                Node::Obj(id) => Some(c.kind(id)),
                _ => None,
            };
            object
                .is_none_or(|kind| kind == Kind::Number)
                .then_some(false)
        }
        _ => None,
    }
}

/// The text of a coordinate of a wrapped point, read back exactly.
pub(crate) fn coordinate_text(v: f64) -> String {
    if v.is_nan() {
        "?".into()
    } else if v.is_infinite() {
        if v > 0.0 { "∞" } else { "-∞" }.into()
    } else {
        format!("{v}")
    }
}

/// `CmdOneListFunction` for `FitLineX` and `FitLineY`: two or more points
/// or plain numbers become one list, a freehand function the list of its
/// sample points. `None` when the arguments are none of these.
pub(crate) fn wrap_fit_call(c: &Construction, func: &str, args: &[&str]) -> Option<String> {
    let items: Vec<String> = match args {
        [single] => freehand_samples(c, c.id(single)?)?
            .into_iter()
            .map(|(x, y)| format!("({}, {})", coordinate_text(x), coordinate_text(y)))
            .collect(),
        [first, ..] => {
            let class = wrap_class(c, first)?;
            if !args.iter().all(|arg| wrap_class(c, arg) == Some(class)) {
                return None;
            }
            args.iter().map(|arg| arg.to_string()).collect()
        }
        [] => return None,
    };
    Some(format!("{func}({{{}}})", items.join(", ")))
}

/// The commands that read a freehand function as its sample points
/// (`CmdOneListFunction.process` of one argument) and that the kernel has.
const FREEHAND_READERS: &[&str] = &[
    "Mean",
    "mean",
    "Variance",
    "SD",
    "stdevp",
    "SampleVariance",
    "SampleSD",
    "stdev",
    "MAD",
    "mad",
    "Median",
    "Q1",
    "Quartile1",
    "Q3",
    "Quartile3",
    "Mode",
    "GeometricMean",
    "HarmonicMean",
    "RootMeanSquare",
    "SigmaXX",
    "FitLine",
    "FitLineX",
    "FitLineY",
];

/// `text` with every call of [`FREEHAND_READERS`] whose single argument is a
/// freehand function replaced by the call of the list of its sample points,
/// as the reference saves it. `None` when there is no such call.
pub(crate) fn freeze_freehand_calls(c: &Construction, text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i, mut quoted, mut changed) = (0, 0, false, false);
    while i < bytes.len() {
        let ch = bytes[i];
        if ch == b'"' {
            quoted = !quoted;
            i += 1;
            continue;
        }
        let starts_word = !quoted
            && ch.is_ascii_alphabetic()
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'));
        if !starts_word {
            i += 1;
            continue;
        }
        let end = i + bytes[i..]
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric())
            .count();
        let name = &text[i..end];
        let open = end + bytes[end..].iter().take_while(|b| **b == b' ').count();
        if !FREEHAND_READERS.contains(&name) || !matches!(bytes.get(open), Some(b'(' | b'[')) {
            i = end;
            continue;
        }
        let Some(close) = matching_close(bytes, open) else {
            i = end;
            continue;
        };
        let argument = text[open + 1..close].trim();
        let samples = c.id(argument).and_then(|id| freehand_samples(c, id));
        if let Some(samples) = samples {
            let points: Vec<String> = samples
                .into_iter()
                .map(|(x, y)| format!("({}, {})", coordinate_text(x), coordinate_text(y)))
                .collect();
            out.push_str(&text[copied..i]);
            out.push_str(&format!("{name}({{{}}})", points.join(", ")));
            copied = close + 1;
            changed = true;
            i = close + 1;
        } else {
            i = end;
        }
    }
    changed.then(|| {
        out.push_str(&text[copied..]);
        out
    })
}

/// The index of the bracket that closes the one at `open`, outside texts.
fn matching_close(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    for (k, &b) in bytes.iter().enumerate().skip(open) {
        match b {
            b'"' => quoted = !quoted,
            b'(' | b'[' | b'{' if !quoted => depth += 1,
            b')' | b']' | b'}' if !quoted => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::script::{frozen_freehand_line, load};
    use crate::Value;

    #[test]
    fn a_statistic_of_a_freehand_function_reads_its_samples_of_this_moment() {
        let c = load("f = Function({0, 4, 1, 3, 5})\ng(x) = x^2").unwrap();
        assert_eq!(
            frozen_freehand_line(&c, "m = 2 Mean(f) + SD( f )").as_deref(),
            Some("m = 2 Mean({(0, 1), (2, 3), (4, 5)}) + SD({(0, 1), (2, 3), (4, 5)})")
        );
        assert_eq!(
            frozen_freehand_line(&c, "g: FitLineY[f]").as_deref(),
            Some("g: FitLineY({(0, 1), (2, 3), (4, 5)})")
        );
        for unchanged in [
            "t = \"Mean(f)\"",
            "m = Mean(g)",
            "m = Sum(f)",
            "m = Mean(f) # c",
        ] {
            assert_eq!(frozen_freehand_line(&c, unchanged), None, "{unchanged}");
        }
    }

    #[test]
    fn separate_points_and_numbers_fit_as_one_list() {
        let c = load(
            "P = (1, 2)\nQ = (3, 5)\nR = (4, 4)\n\
             g = FitLineY(P, Q, R)\nh = FitLineY({P, Q, R})\nk = FitLineX(1, 2, 3)",
        )
        .unwrap();
        let line = |label| c.value(c.id(label).unwrap());
        assert_eq!(line("g"), line("h"));
        assert!(matches!(line("g"), Value::Line { .. }));
        assert!(!line("k").is_defined());
        let mixed = load("P = (1, 2)\ng = FitLineY(P, 2)");
        assert!(mixed.is_err());
    }
}
