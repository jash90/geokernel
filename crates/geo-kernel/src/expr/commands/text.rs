// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNodeEvaluator.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentText.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoName.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoText.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoVerticalText.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

mod format;
pub(in crate::expr) use format::conic_index_equation;
pub(crate) use format::{expand_function_calls, expanded_body, parameter_expression, xml_number};
pub(super) use format::{function_expression_has_value, function_has_value};
mod frequency;
mod numeric;
mod references;
mod rounding;
pub(crate) mod strings;
mod table;

use std::ops::Range;

use crate::expr::eval::{Ctx, Val};
use crate::expr::parse::Parser;
use crate::expr::{types, Elem, Node, Ty, NONE};
use crate::kernel::text::TextRounding;
use crate::kernel::text::{TextPosition, TextPresentation};
use crate::kernel::{Construction, Def, Id, Kind, Value};

/// Bound the result of concatenation, replacement or the expansion of a list.
const MAX_TEXT_BYTES: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextOp {
    Display,
    Formula,
    Vertical,
    Rotate,
    Ordinal,
    Fraction,
    Scientific,
    Surd,
    Continued,
    Table,
    FrequencyTable,
    LetterToUnicode,
    UnicodeToLetter,
    TextToUnicode,
    UnicodeToText,
    ReplaceAll,
    Split,
    IndexOf,
    Length,
    Take,
    Sum,
    /// `First(text[, n])` of a text (`AlgoFirstString`).
    First,
    /// `Last(text[, n])` of a text (`AlgoLastString`).
    Last,
    /// `Element(text, n)`: one character of a text (`AlgoTextElement`).
    TextElement,
    /// `Simplify(text)`: tidies the signs of a formula text
    /// (`AlgoSimplifyText`).
    Simplify,
    /// `ParseToNumber(text)`: the number the text gives when it is typed
    /// (`AlgoParseToNumberOrFunction`).
    ParseToNumber,
}

pub(super) const NAMES: &[&str] = &[
    "Text",
    "FormulaText",
    "LaTeX",
    "VerticalText",
    "RotateText",
    "Ordinal",
    "FractionText",
    "ScientificText",
    "SurdText",
    "ContinuedFraction",
    "TableText",
    "FrequencyTable",
    "LetterToUnicode",
    "UnicodeToLetter",
    "TextToUnicode",
    "UnicodeToText",
    "ReplaceAll",
    "Split",
    "IndexOf",
    "Length",
    "Take",
    "Name",
    "Sum",
    "ParseToNumber",
];

pub(super) fn parse(p: &mut Parser<'_>, name: &str) -> Result<Option<u32>, String> {
    let op = match name {
        "Text" => TextOp::Display,
        "FormulaText" | "LaTeX" => TextOp::Formula,
        "VerticalText" => TextOp::Vertical,
        "RotateText" => TextOp::Rotate,
        "Ordinal" => TextOp::Ordinal,
        "FractionText" => TextOp::Fraction,
        "ScientificText" => TextOp::Scientific,
        "SurdText" => TextOp::Surd,
        "ContinuedFraction" => TextOp::Continued,
        "TableText" => TextOp::Table,
        "FrequencyTable" => TextOp::FrequencyTable,
        "LetterToUnicode" => TextOp::LetterToUnicode,
        "UnicodeToLetter" => TextOp::UnicodeToLetter,
        "TextToUnicode" => TextOp::TextToUnicode,
        "UnicodeToText" => TextOp::UnicodeToText,
        "ReplaceAll" => TextOp::ReplaceAll,
        "Split" => TextOp::Split,
        "IndexOf" => TextOp::IndexOf,
        "Length" => TextOp::Length,
        "Take" => TextOp::Take,
        "Name" => return parse_name(p),
        // `Sum` of texts concatenates them (`TextFold`); of one argument
        // the list itself, of several the wrapped arguments — but never
        // two (`CmdSum` wants a list first). Anything else is the
        // statistics group's command, so it must fall through.
        "Sum" => {
            return p.typed_list_command(|p, args| {
                if !args
                    .iter()
                    .all(|&(_, ty, _)| matches!(ty, Some(Ty::Text | Ty::List(Elem::Text))))
                    || args.len() == 2
                    || matches!(args, [(_, Some(Ty::Text), _)])
                {
                    return Ok(None);
                }
                let roots: Vec<_> = args.iter().map(|&(root, _, _)| root).collect();
                Ok(Some(call_node(p, TextOp::Sum, &roots)))
            });
        }
        "First" => TextOp::First,
        "Last" => TextOp::Last,
        "Element" => TextOp::TextElement,
        "ParseToNumber" => TextOp::ParseToNumber,
        _ => return Ok(None),
    };
    if matches!(
        op,
        TextOp::Length
            | TextOp::IndexOf
            | TextOp::Take
            | TextOp::First
            | TextOp::Last
            | TextOp::TextElement
    ) {
        return p.list_command(|p, args, _| {
            // `IndexOf` takes its text form only when the haystack is a
            // text too (`CmdIndexOf`); the others read their first argument
            let text_at = |i: usize| args.get(i).is_some_and(|&a| p.is_text(a));
            let takes = match op {
                TextOp::IndexOf => text_at(0) && text_at(1),
                _ => text_at(0),
            };
            if takes {
                return Ok(Some(call_node(p, op, args)));
            }
            Ok(None)
        });
    }
    let args = p.arguments()?;
    if matches!(op, TextOp::ParseToNumber) {
        references::read_references(p, &args);
    }
    let node = call_node(p, op, &args);
    Ok(Some(p.push(node)))
}

/// `Name(g)`: the label of the object `g` as a fixed string (`AlgoName`).
/// An anonymous command result prints its definition without substitution.
fn parse_name(p: &mut Parser<'_>) -> Result<Option<u32>, String> {
    let args = p.arguments()?;
    match args[..] {
        [arg] => match p.nodes[arg as usize] {
            Node::Obj(id) => {
                let label = p.name_in_tool(id).unwrap_or(p.label(id)).to_owned();
                if label.starts_with('\0') {
                    let (command, args) =
                        p.c.construction_source(id)
                            .and_then(crate::script::split_call)
                            .ok_or("`Name` needs an object with a label")?;
                    let printed = args
                        .iter()
                        .map(|arg| parameter_expression(p.c, arg))
                        .collect::<Option<Vec<_>>>()
                        .ok_or("cannot format the command arguments")?;
                    return Ok(Some(
                        p.text_literal(&format!("{command}({})", printed.join(", "))),
                    ));
                }
                Ok(Some(p.text_literal(&label)))
            }
            _ => Err("`Name` needs an object".into()),
        },
        _ => Err(format!("`Name` does not take {} argument(s)", args.len())),
    }
}

pub(in crate::expr) fn call_node(p: &mut Parser<'_>, op: TextOp, args: &[u32]) -> Node {
    let first = p.nodes.len() as u32;
    for &arg in args {
        p.push(Node::Item(arg));
    }
    Node::TextCmd(op, first, args.len() as u32)
}

pub(in crate::expr) fn result_type(
    c: &Construction,
    op: TextOp,
    nodes: &[Node],
    types: &[Ty],
    range: Range<usize>,
) -> Result<Ty, String> {
    use TextOp::*;
    use Ty::{Bool, Complex, Text, Vec};
    let args = &types[range.clone()];
    let point =
        |i: usize| types::vec_kind(c, nodes, types, (range.start + i) as u32) == Kind::Point;
    let number = |t: Ty| matches!(t, Ty::Num(_));
    let list = |t: Ty| matches!(t, Ty::List(_));
    let valid = match (op, args) {
        (Display, [_] | [_, Bool]) => true,
        (Display, [_, Vec] | [_, Vec, Bool] | [_, Vec, Bool, Bool]) => point(1),
        (Display, [_, Vec, Bool, Bool, x]) => point(1) && number(*x),
        (Display, [_, Vec, Bool, Bool, x, y]) => point(1) && number(*x) && number(*y),
        (Formula, [_] | [_, Bool] | [_, Bool, Bool]) => true,
        (Vertical, [Text]) => true,
        (Vertical, [Text, Vec]) => point(1),
        (Rotate, [Text, angle]) => number(*angle),
        (Rotate, [Text, angle, Vec]) => number(*angle) && point(2),
        (Surd, [Vec] | [Complex]) => point(0),
        (Fraction, [Vec]) => point(0),
        (Ordinal | Scientific | Surd | Continued | UnicodeToLetter, [x]) => number(*x),
        (Fraction, [x] | [x, Bool]) => number(*x),
        (Scientific, [x, y]) => number(*x) && number(*y),
        (Surd, [x, y]) => number(*x) && list(*y),
        (Continued, [x, Bool]) => number(*x),
        (Continued, [x, y] | [x, y, Bool]) => number(*x) && number(*y),
        (Table, args) => table::valid_types(args),
        (FrequencyTable, args) => frequency::valid_types(args),
        (Length | LetterToUnicode | TextToUnicode | Simplify | ParseToNumber, [Text]) => true,
        (UnicodeToText, [a]) | (Split, [Text, a]) => list(*a),
        (ReplaceAll, [Text, Text, Text]) => true,
        (Sum, [Text, ..]) => true,
        (Sum, [Ty::List(Elem::Text)]) => true,
        (IndexOf, [Text, Text]) => true,
        (IndexOf, [Text, Text, n]) | (Take, [Text, n]) => number(*n),
        (Take, [Text, a, b]) => number(*a) && number(*b),
        (First | Last, [Text]) => true,
        (First | Last, [Text, n]) => number(*n),
        (TextElement, [Text, n]) => number(*n),
        _ => false,
    };
    if !valid {
        return Err("invalid arguments to the text command".into());
    }
    Ok(match op {
        LetterToUnicode | Length | IndexOf | ParseToNumber => Ty::Num(0),
        TextToUnicode => Ty::List(Elem::Num),
        Split => Ty::List(Elem::Text),
        _ => Text,
    })
}

/// The value of a point or a vector that prints in a coordinate style
/// other than the Cartesian one: `1 + 2ί` or `(2.24; 63.43°)`.
pub(crate) fn coordinate_value(c: &Construction, id: Id) -> Option<String> {
    use crate::algo::point::CoordMode;
    let style = c
        .coordinate_mode(id)
        .filter(|style| *style != CoordMode::Cartesian)?;
    match c.value(id) {
        Value::Point { x, y } | Value::Vector { x, y } if x.is_finite() && y.is_finite() => {
            Some(format::styled_coordinates(x, y, style, false))
        }
        _ => None,
    }
}

impl<const M: bool> Ctx<'_, M> {
    fn text_args(&self, first: u32, count: u32) -> impl Iterator<Item = u32> + '_ {
        (first..first + count).map(|i| match self.node(i) {
            Node::Item(arg) => arg,
            _ => unreachable!("a text argument is wrapped in an item node"),
        })
    }

    fn bounded_text(&self, size: usize) -> Option<()> {
        (size <= MAX_TEXT_BYTES && self.meter.is_none_or(|m| m.charge(size as u64))).then_some(())
    }

    pub(crate) fn concatenate(&self, a: u32, b: u32) -> Option<String> {
        let mut left = self.value_string(a);
        let right = self.value_string(b);
        self.bounded_text(left.len().checked_add(right.len())?)?;
        left.push_str(&right);
        Some(left)
    }

    /// `StringUtil.string`: the text `a` written `(int) b` times.
    pub(crate) fn repeat_text(&self, a: u32, b: u32) -> Option<String> {
        let text = self.value_string(a);
        let n = self.full_number(b);
        // `(int)` of `NaN` is 0, of a large number the largest int
        let n = if n.is_nan() {
            0
        } else {
            n.clamp(0.0, f64::from(i32::MAX)) as usize
        };
        self.bounded_text(text.len().checked_mul(n)?)?;
        Some(text.repeat(n))
    }

    pub(crate) fn value_string(&self, i: u32) -> String {
        let latex = self.text_latex();
        if self.e.tys[i as usize] == Ty::Text {
            // An undefined GeoText has an empty value string.
            return self
                .text(i)
                .map_or_else(String::new, std::borrow::Cow::into_owned);
        }
        if matches!(self.e.tys[i as usize], Ty::List(_)) {
            return format::list_value(self, i, latex).unwrap_or_else(|| "?".into());
        }
        if let Node::Obj(id) | Node::FunctionObject(id) = self.node(i) {
            // `GeoTurtle.toValueString` gives a null
            if self.c.turtle(id).is_some() {
                return "null".into();
            }
            let v = self.c.value(id);
            if v.is_defined() {
                if let Some(exact) = self.symbolic_text_value(id, latex) {
                    return exact;
                }
            }
            if !matches!(v, Value::Number(_) | Value::Undefined) {
                return format::object_value(self, id, latex).unwrap_or_else(|| "?".into());
            }
        }
        let evaluated = self.full(i);
        match evaluated.val {
            Val::N(v) if self.e.tys[i as usize] == Ty::Num(1) && !v.is_nan() => {
                format_angle_in(v, self.text_rounding)
            }
            Val::N(v) if v == std::f64::consts::PI => format_number_with_template(v, latex),
            Val::N(v) if self.text_rounding.is_some() => {
                let rounding = self.text_rounding.expect("checked above");
                match evaluated.dec.as_ref().and_then(|exact| exact.get(v)) {
                    Some(exact) => rounding::exact(
                        &exact,
                        v,
                        latex,
                        rounding,
                        self.c.kernel_significant_figures(),
                    ),
                    None => rounding::number(v, latex, rounding),
                }
            }
            Val::N(v) => {
                let rounded = evaluated
                    .dec
                    .as_ref()
                    .and_then(|exact| exact.get(v))
                    .and_then(|decimal| decimal.set_scale_half_up(2))
                    .map_or(v, |decimal| decimal.to_f64());
                format_number_with_template(rounded, latex)
            }
            Val::V(x, y) if x.is_finite() && y.is_finite() => {
                format::coordinates(x, y, latex, self.text_rounding)
            }
            // `GeoVec2D.toString` of a complex number, whatever its parts
            Val::C(x, y) if x.is_finite() && y.is_finite() => {
                format::complex_coordinates(x, y, latex, self.text_rounding)
            }
            Val::B(b, true) => b.to_string(),
            _ => "?".into(),
        }
    }

    pub(crate) fn text_command(&self, op: TextOp, first: u32, count: u32) -> Option<String> {
        use TextOp::*;
        let args: Vec<_> = self.text_args(first, count).collect();
        let a = args[0];
        let b = args.get(1).copied();
        let c = args.get(2).copied();
        let flag = |i: u32| matches!(self.full(i).val, Val::B(true, _));
        let number = |i| self.full_number(i);
        let result = match op {
            Display | Formula | Vertical | Rotate => format::evaluate(self, op, &args),
            Ordinal => numeric::ordinal(number(a)),
            Fraction if self.e.tys[a as usize] == Ty::Vec => match self.full(a).val {
                Val::V(x, y) => Some(numeric::fraction_point(x, y)),
                _ => Some(numeric::fraction(f64::NAN, true)),
            },
            Fraction => Some(numeric::fraction(number(a), b.is_none_or(flag))),
            Scientific => numeric::scientific(number(a), b.map(number)),
            Surd if matches!(self.e.tys[a as usize], Ty::Vec | Ty::Complex) => {
                Some(numeric::surd_point(self, a))
            }
            Surd => numeric::surd(self, a, b.unwrap_or(NONE)),
            Continued => {
                let boolean = b.filter(|&i| self.e.tys[i as usize] == Ty::Bool);
                let level = b.filter(|i| Some(*i) != boolean).map(number);
                numeric::continued(number(a), level, c.or(boolean).is_some_and(flag))
            }
            Table => table::evaluate(self, &args),
            FrequencyTable => frequency::evaluate(self, first, &args),
            UnicodeToLetter | UnicodeToText | ReplaceAll | Take | Sum | First | Last
            | TextElement => strings::evaluate(self, op, &args),
            Simplify => return self.simplified_text(self.text(a)?.as_ref()),
            _ => None,
        }?;
        self.bounded_text(result.len())?;
        Some(result)
    }

    pub(in crate::expr) fn simplified_text(&self, input: &str) -> Option<String> {
        // The passes work on characters, four bytes each.
        let charge = |characters: usize| {
            (characters <= MAX_TEXT_BYTES
                && self.meter.is_none_or(|m| m.charge(characters as u64 * 4)))
            .then_some(())
        };
        let result = strings::simplify(input, &charge)?;
        self.bounded_text(result.len())?;
        Some(result)
    }

    pub(crate) fn text_is_latex(&self, i: u32) -> bool {
        match self.node(i) {
            Node::Obj(id) if self.c.kind(id) == Kind::Text => self
                .c
                .text_presentation(id)
                .is_some_and(|style| style.latex),
            Node::TextCmd(op, first, count) => self.text_style(op, first, count).latex,
            _ => false,
        }
    }

    pub(in crate::expr) fn text_style(
        &self,
        op: TextOp,
        first: u32,
        count: u32,
    ) -> TextPresentation {
        let args: Vec<_> = self.text_args(first, count).collect();
        let mut s = TextPresentation::default();
        if matches!(op, TextOp::Table | TextOp::FrequencyTable) {
            s.position = TextPosition::Screen { x: 0.0, y: 0.0 };
        }
        let anchor = match op {
            TextOp::Display
                if args
                    .get(1)
                    .is_some_and(|&a| self.e.tys[a as usize] == Ty::Vec) =>
            {
                args.get(1)
            }
            TextOp::Vertical => args.get(1),
            TextOp::Surd => args.first().filter(
                |&&arg| matches!(self.node(arg), Node::Obj(id) if self.c.kind(id) == Kind::Point),
            ),
            _ => None,
        };
        if let Some(&anchor) = anchor {
            s.fixed = true;
            s.position = match self.node(anchor) {
                Node::Obj(id) if self.c.kind(id) == Kind::Point => TextPosition::Point(id),
                _ => match self.full(anchor).val {
                    Val::V(x, y) if x.is_finite() && y.is_finite() => TextPosition::World { x, y },
                    _ => TextPosition::Undefined,
                },
            };
        }
        s.latex = match op {
            TextOp::Display => args
                .get(3)
                .is_some_and(|&arg| matches!(self.full(arg).val, Val::B(true, _))),
            TextOp::Formula
            | TextOp::Vertical
            | TextOp::Rotate
            | TextOp::Fraction
            | TextOp::Scientific
            | TextOp::Surd
            | TextOp::Continued
            | TextOp::Table
            | TextOp::FrequencyTable => true,
            _ => false,
        };
        if op == TextOp::Rotate {
            s.serif = match &self.e.extra {
                crate::expr::StoredExtra::Text(result) if matches!(self.node(self.e.root), Node::TextCmd(_, f, _) if f == first) => {
                    result.presentation.serif
                }
                _ => match self.node(args[0]) {
                    Node::Obj(id) => self
                        .c
                        .text_presentation(id)
                        .is_some_and(|style| style.serif),
                    _ => false,
                },
            };
        }
        if op == TextOp::Display {
            let align = |i: usize| {
                args.get(i)
                    .map(|&a| self.full_number(a) as i32)
                    .filter(|v| (-1..=1).contains(v))
            };
            s.horizontal = align(4);
            s.vertical = align(5);
        }
        s
    }
}

/// An angle in degrees, with the rounding of the text when it has one.
pub(super) fn format_angle_in(value: f64, rounding: Option<TextRounding>) -> String {
    let degrees = value.to_degrees();
    let nearest = (degrees * 100_000.0).round();
    let degrees = if (degrees * 100_000.0 - nearest).abs() < 1e-7 {
        nearest / 100_000.0
    } else {
        degrees
    };
    match rounding {
        Some(rounding) => format!("{}°", rounding::number(degrees, false, rounding)),
        None => format!("{}°", format_number(degrees)),
    }
}

pub(in crate::expr) fn format_number(value: f64) -> String {
    format_number_with_template(value, false)
}

// StringTemplate uses its own pi and scientific notation for LaTeX.
pub(in crate::expr) fn format_number_with_template(value: f64, latex: bool) -> String {
    if value.is_nan() {
        return "?".into();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-∞"
        } else {
            "∞"
        }
        .into();
    }
    if value == std::f64::consts::PI {
        return if latex { r"\pi " } else { "π" }.into();
    }
    if value.abs() >= (1u64 << 53) as f64 {
        const SUPERSCRIPT: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
        let scientific = format!("{value:.14e}");
        let (mantissa, exponent) = scientific.split_once('e').unwrap();
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        if latex {
            return format!(r"{mantissa} \cdot 10^{{{exponent}}}");
        }
        let mut formatted = mantissa.to_owned();
        formatted.push_str(" ⋅ 10");
        formatted.extend(
            exponent
                .bytes()
                .map(|digit| SUPERSCRIPT[usize::from(digit - b'0')]),
        );
        return formatted;
    }
    let mut out = String::new();
    crate::kernel::control::write_decimal(&mut out, value, 2);
    out
}

pub(crate) fn superscript(s: &str) -> Option<String> {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    s.chars()
        .map(|c| match c {
            '-' => Some('⁻'),
            c => Some(DIGITS[c.to_digit(10)? as usize]),
        })
        .collect()
}

pub(super) fn format_value(value: Value) -> String {
    format_value_in(value, None)
}

/// `format_value` with the rounding of a text.
pub(super) fn format_value_in(value: Value, rounding: Option<TextRounding>) -> String {
    let format = |v| match rounding {
        Some(rounding) => rounding::number(v, false, rounding),
        None => format_number(v),
    };
    let number = match value {
        Value::Number(v) => v,
        Value::Point { x, y } | Value::Vector { x, y } => {
            return format!("({}, {})", format(x), format(y))
        }
        Value::Bool(b) => return b.to_string(),
        Value::Segment { x1, y1, x2, y2 } => crate::algo::measure::segment_length(x1, y1, x2, y2),
        Value::Polygon { area, .. } => area.abs(),
        Value::PolyLine { length, .. } => length,
        Value::Arc { length } => length,
        Value::Sector { area, .. } => area,
        _ => f64::NAN,
    };
    format(number)
}

pub(in crate::expr) fn is_independent(c: &Construction, id: crate::Id) -> bool {
    let Def::Expr(d) = c.def(id) else {
        return false;
    };
    let entry = crate::expr::entry(c, d);
    d.kind() == Kind::Text
        && entry.parents.is_empty()
        && !entry.nodes.iter().any(|n| {
            matches!(
                n,
                Node::TextCmd(..)
                    | Node::Relation { .. }
                    | Node::Base { .. }
                    | Node::Cmd(..)
                    | Node::If(crate::expr::IfMode::Algo, ..)
                    | Node::ListOp(..)
            )
        })
}

/// AlgoSimplifyText reads the first character before writing the result.
pub(in crate::expr) fn simplify_argument(nodes: &[Node], root: u32) -> Option<u32> {
    match nodes[root as usize] {
        Node::TextCmd(TextOp::Simplify, first, 1) => match nodes[first as usize] {
            Node::Item(argument) => Some(argument),
            _ => None,
        },
        _ => None,
    }
}
