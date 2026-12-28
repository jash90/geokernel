//! Commands that take a shape by its number or by its graph
//! (`GeoNumberValue`, `isRealValuedFunction`): `Dilate(A, s)` scales by the
//! length of the segment `s`, `Integral(l, 0, 2)` integrates the line `l`.

use super::split_call;
use crate::{Construction, Id, Kind};

#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Number,
    Function,
    /// A function read for its zeros (`GeoLine.getFunctionForRoot`), which a
    /// vertical line has too.
    Zeros,
    /// A function, and no segment.
    Unbounded,
    /// A function, and no number.
    Graph,
    /// Neither a shape nor a number in the place of a function.
    Refused,
}

/// What the command takes in the place `index`, where the parsers of the
/// commands know a labelled number or a labelled function only.
fn slot(c: &Construction, command: &str, args: &[&str], index: usize) -> Option<Slot> {
    use Slot::*;
    let kind = |i: usize| args.get(i).and_then(|arg| c.id(arg)).map(|id| c.kind(id));
    let is_point = |i: usize| match kind(i) {
        Some(kind) => kind == Kind::Point,
        None => crate::expr::is_point_argument(c, args[i]),
    };
    let is_number = |i: usize| match kind(i) {
        Some(kind) => kind.is_number(),
        None => crate::expr::is_number_argument(c, args[i]),
    };
    Some(match (command, args.len(), index) {
        ("Dilate" | "Rotate", 2 | 3, 1) => Number,
        ("Segment", 2, 1) if is_point(0) => Number,
        ("Circle", 2, 1) if is_point(0) && kind(1) != Some(Kind::Segment) => Number,
        ("Polygon" | "Angle", 3, 2) if is_point(0) && is_point(1) => Number,
        ("Vertex" | "Corner", 1, 0) if kind(0) == Some(Kind::Segment) => Number,
        ("Coefficients", 1, 0)
            if matches!(kind(0), Some(Kind::Line | Kind::Ray | Kind::Segment)) =>
        {
            Refused
        }
        ("Point", 2, 1) if !is_point(0) => Number,
        ("Element" | "Derivative", 2, 1) | ("Slider", 2..=4, 0..=2) | ("Curve", 5, 3 | 4) => Number,
        ("Integral" | "NIntegral" | "IntegralBetween", 1 | 3..=5, 0) => Function,
        ("Integral" | "NIntegral" | "IntegralBetween", 3, 1 | 2) => Number,
        // CmdIntegral tries two graphs before the three-number form.
        // NIntegral skips this branch and a boolean fourth argument is
        // the evaluate flag of the single-graph form.
        ("Integral" | "NIntegral" | "IntegralBetween", 4, 1)
            if command == "NIntegral"
                || matches!(
                    kind(1),
                    Some(Kind::Boolean | Kind::Polygon | Kind::PolyLine | Kind::Arc | Kind::Sector)
                )
                || kind(3) == Some(Kind::Boolean)
                || (kind(3).is_none() && crate::expr::is_boolean_argument(c, args[3])) =>
        {
            Number
        }
        ("Integral" | "NIntegral" | "IntegralBetween", 4 | 5, 1) => Function,
        ("Integral" | "NIntegral" | "IntegralBetween", 4, 3) if kind(3) == Some(Kind::Boolean) => {
            return None
        }
        ("Integral" | "NIntegral" | "IntegralBetween", 4 | 5, 2 | 3) => Number,
        ("LowerSum" | "UpperSum", 4, 0) => Unbounded,
        ("LeftSum" | "TrapezoidalSum", 4, 0) | ("RectangleSum", 5, 0) => Function,
        ("LowerSum" | "UpperSum" | "LeftSum" | "TrapezoidalSum", 4, _) | ("RectangleSum", 5, _) => {
            Number
        }
        // the intersection of two functions
        ("Root", 2, _) if kind(1) == Some(Kind::Function) => return None,
        ("Root", 1..=3, 0) | ("Roots", 1 | 3, 0) | ("ComplexRoot", 1, 0) => Zeros,
        ("Extremum", 1 | 3, 0) | ("TurningPoint" | "InflectionPoint", 1, 0) => Function,
        ("Root", 2 | 3, 1 | 2) | ("Roots" | "Extremum", 3, 1 | 2) => Number,
        ("Function" | "$functionInterval", 3, 0) => Graph,
        ("Function" | "$functionInterval", 3, 1 | 2) => Number,
        ("Tangent", 2, 0) if kind(1) == Some(Kind::Function) => Number,
        ("Tangent", 2, 1) if is_number(0) => Function,
        // the tangents of a conic through a point are another form
        ("Tangent", 2, 1)
            if is_point(0)
                && !matches!(
                    kind(1),
                    Some(Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector)
                ) =>
        {
            Function
        }
        ("Intersect", 4, 0 | 1) => Function,
        ("Intersect", 4, 2 | 3) => Number,
        ("RemovableDiscontinuity", 1, 0) | ("Sum" | "Product", 4, 2 | 3) => Refused,
        _ => return None,
    })
}

/// The text in the place of the labelled object, `None` where the parsers
/// take the label.
fn operand(c: &Construction, id: Id, label: &str, slot: Slot) -> Result<Option<String>, ()> {
    use Kind::*;
    let kind = c.kind(id);
    let measured = matches!(kind, Segment | Polygon | PolyLine | Arc | Sector);
    let line = matches!(kind, Line | Ray | Segment);
    let graph = line || kind == Conic && crate::expr::evaluatable::coefficients(c, id).is_some();
    Ok(Some(match slot {
        Slot::Number if measured => format!("1 {label}"),
        Slot::Number if kind == Boolean => format!("If({label}, 1, 0)"),
        Slot::Number => return Ok(None),
        Slot::Refused if measured || line => return Err(()),
        Slot::Refused => return Ok(None),
        Slot::Unbounded if kind == Segment => return Err(()),
        Slot::Zeros if line => format!("x({label}) x + z({label})"),
        _ if graph => format!("{label}(x)"),
        _ if measured || slot == Slot::Graph && kind.is_number() => return Err(()),
        _ if kind.is_number() => format!("{label} + 0x"),
        _ => return Ok(None),
    }))
}

/// The call with `x` in the place of `t` that names no object: `Slope(t)` is
/// the slope of the function `t`, `Slope(tt)` that of `t^2`. `Slope` takes `y`
/// or `z` too.
fn free_variable(c: &Construction, command: &str, args: &[&str]) -> Option<String> {
    let index = match (command, args.len()) {
        ("Slope" | "Derivative" | "Root" | "Extremum", 1) | ("Integral", 1 | 3) => 0,
        ("Tangent", 2) => 1,
        _ => return None,
    };
    let name = args[index];
    if command == "Slope" && name.contains('t') && c.id("t").is_none() {
        use crate::expr::lex::{tokens, Tok};
        let mut changed = name.to_owned();
        let mut replaced = false;
        for token in tokens(name).ok()?.into_iter().rev() {
            if let Tok::Name { text, call: false } = token.tok {
                if text == "x" {
                    return None;
                }
                if text == "t" {
                    changed.replace_range(token.start..token.end, "x");
                    replaced = true;
                }
            }
        }
        if replaced {
            return Some(format!("Slope({changed})"));
        }
    }
    let variable = name.chars().next()?;
    let known = variable == 't' || command == "Slope" && (name == "y" || name == "z");
    if !known
        || !name.chars().all(|ch| ch == variable)
        || c.id(name).is_some()
        || c.id(&name[..variable.len_utf8()]).is_some()
    {
        return None;
    }
    let power = format!("x^{}", name.len());
    let mut args = args.to_vec();
    args[index] = if name.len() == 1 { "x" } else { &power };
    Some(format!("{command}({})", args.join(", ")))
}

/// Runs a call that names shapes in the place of numbers or functions with
/// their values. The objects it makes keep the call as typed.
pub(super) fn define(
    c: &mut Construction,
    rhs: &str,
    run: impl FnOnce(&mut Construction, &str) -> Result<Option<Id>, String>,
) -> Option<Result<Option<Id>, String>> {
    let (command, args) = split_call(rhs)?;
    let mut operands = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        let Some(id) = c.id(arg) else { continue };
        let Some(slot) = slot(c, command, &args, index) else {
            continue;
        };
        // CmdSlider hands a GeoBoolean endpoint to setIntervalMin/Max as
        // it is (GeoBoolean is a GeoNumberValue). Only a GeoNumeric
        // registers a min/max listener, so `If(b, 1, 0)` in its place
        // would clamp the slider whenever the boolean changes. The kernel
        // keeps the boolean itself as the endpoint. Step and speed still
        // take the number.
        if command == "Slider" && index < 2 && c.kind(id) == Kind::Boolean {
            continue;
        }
        match operand(c, id, arg, slot) {
            Ok(None) => {}
            Ok(Some(text)) => operands.push((index, text)),
            Err(()) => return Some(Err(format!("invalid arguments to `{command}`"))),
        }
    }
    let call = if operands.is_empty() {
        free_variable(c, command, &args)?
    } else {
        let mut texts = args.clone();
        for (index, text) in &operands {
            texts[*index] = text;
        }
        // CmdIntegral resolves a numeric second argument to the four-input
        // initial-value form after trying the difference of two functions.
        let resolved = if matches!(command, "Integral" | "IntegralBetween")
            && args.len() == 4
            && slot(c, command, &args, 1) == Some(Slot::Number)
        {
            "NIntegral"
        } else {
            command
        };
        format!("{resolved}({})", texts.join(", "))
    };
    let from = c.len();
    let start = c.checkpoint();
    let result = run(c, &call);
    if result.is_err() && operands.is_empty() {
        c.discard_since(start);
        // the error of the call as typed says more
        return None;
    }
    let result = result.map_err(|error| {
        operands.iter().fold(error, |error, (index, text)| {
            error.replace(text.as_str(), args[*index])
        })
    });
    if result.is_ok() {
        // `Function` is saved as the condition that it makes, whose value has to be a number
        let source = match (command, operands.first()) {
            ("Function", Some((0, text))) => {
                format!("Function({text}, {})", args[1..].join(", "))
            }
            _ => rhs.to_owned(),
        };
        super::remember_outputs(c, from, &source);
    }
    Some(result)
}
