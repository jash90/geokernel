// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoText.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLaTeX.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoRotateText.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoVerticalText.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ConditionalSerializer.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

mod curve_image;
mod expand;
pub(crate) use expand::{expanded as expand_function_calls, expanded_body};
mod expression;
mod object;
pub(in crate::expr) use object::conic_index_equation;
mod translated_function;

use super::{format_number_with_template, format_value, TextOp, MAX_TEXT_BYTES};
use crate::algo::polygon::{Count, PolygonDef};
use crate::algo::vector::VectorDef;
use crate::expr::eval::{Ctx, Env, Val};
use crate::expr::{self, Entry, Node, Slot, Ty};
use crate::kernel::text::TextRounding;
use crate::kernel::{Def, Id, Kind, Value};

pub(in crate::expr::commands) fn function_has_value<const M: bool>(
    ctx: &Ctx<'_, M>,
    id: Id,
) -> Option<bool> {
    // a copy of a list element shows the value of what it copies; a
    // function a calculus command made that of the tree of its record
    let id = expr::copied_object(ctx.c, id).unwrap_or(id);
    let Some(entry) = expr::function_object_entry(ctx.c, id) else {
        return Some(true);
    };
    let meter = ctx
        .meter
        .is_none()
        .then(|| expr::eval::Lists::new(Vec::new()));
    let nested = Ctx::<true> {
        meter: ctx.meter.or(meter.as_ref()),
        ..Ctx::new(ctx.c, entry, &expr::eval::Env::None)
    };
    function_expression_has_value(&nested, entry.root)
}

pub(in crate::expr::commands) fn function_expression_has_value<const M: bool>(
    ctx: &Ctx<'_, M>,
    root: u32,
) -> Option<bool> {
    let format = Format {
        simplify_coefficients: true,
        ..Format::new(false)
    };
    format.has_value(ctx, root)
}

pub(super) fn evaluate<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: TextOp,
    args: &[u32],
) -> Option<String> {
    let input = args[0];
    match op {
        TextOp::Display | TextOp::Formula => describe(ctx, op, args),
        TextOp::Vertical | TextOp::Rotate => {
            let degrees = if op == TextOp::Rotate {
                ctx.full_number(args[1]) * 180.0 / std::f64::consts::PI
            } else {
                90.0
            };
            if !degrees.is_finite()
                || op == TextOp::Vertical && args.get(1).is_some_and(|&i| !defined(ctx, i))
            {
                return Some(String::new());
            }
            let Some(text) = ctx.text(input) else {
                return Some(String::new());
            };
            if ctx.stop(text.len() as u64) {
                return None;
            }
            let degrees = java_double(degrees);
            if ctx.text_is_latex(input) {
                Some(format!(r"\rotatebox{{{degrees}}}{{ {text} }}"))
            } else {
                let text = text.replace('\n', r"\cr ");
                Some(format!(r"\rotatebox{{{degrees}}}{{ \text{{ {text} }}  }}"))
            }
        }
        _ => unreachable!("a different text command"),
    }
}

// Double.toString prints a decimal point for whole numbers and switches
// to scientific notation when the exponent is outside [-3, 7).
fn java_double(value: f64) -> String {
    if value != 0.0 && !(0.001..10_000_000.0).contains(&value.abs()) {
        let scientific = format!("{value:e}");
        let (mantissa, exponent) = scientific.split_once('e').unwrap();
        let suffix = if mantissa.contains('.') { "" } else { ".0" };
        format!("{mantissa}{suffix}E{exponent}")
    } else {
        format!("{value:?}")
    }
}

/// `Kernel.format(BigDecimal)` in the XML template: the exact decimal of a
/// free number at 15 significant digits, as `BigDecimal.toString`.
pub(crate) fn xml_decimal(exact: &crate::expr::decimal::Dec) -> String {
    let value = exact.to_f64();
    if value == 0.0 || !value.is_finite() {
        return xml_number(value);
    }
    // `Math.log10` is exact on a whole power of ten; `f64::log10` does not
    // promise that on every system, so the digits decide it
    let (_, digits, exponent) = exact.parts();
    let zeros = digits.iter().rev().take_while(|&&d| d == 0).count();
    if digits[..digits.len() - zeros] == [1] && exponent + zeros as i64 >= 0 {
        return xml_number(value);
    }
    let log = value.abs().log10();
    if log == log.trunc() {
        return xml_number(value);
    }
    // `min(sigDigits - 1 - floor(log), 16 - floor(log))` with 15 digits
    let scale = 14 - log.floor() as i64;
    let Some(scaled) = exact.set_scale_half_up(scale) else {
        return xml_number(value);
    };
    let (negative, digits, exponent) = scaled.parts();
    let digits: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
    let sign = if negative { "-" } else { "" };
    let count = digits.len() as i64;
    let adjusted = exponent + count - 1;
    if exponent <= 0 && adjusted >= -6 {
        let point = count + exponent;
        return if exponent == 0 {
            format!("{sign}{digits}")
        } else if point > 0 {
            format!(
                "{sign}{}.{}",
                &digits[..point as usize],
                &digits[point as usize..]
            )
        } else {
            format!("{sign}0.{}{digits}", "0".repeat(-point as usize))
        };
    }
    let (first, rest) = digits.split_at(1);
    let rest = if rest.is_empty() {
        String::new()
    } else {
        format!(".{rest}")
    };
    let exponent_sign = if adjusted > 0 { "+" } else { "" };
    format!("{sign}{first}{rest}E{exponent_sign}{adjusted}")
}

/// `Kernel.formatRaw` in the XML template: a whole number as a long,
/// anything else as `MyDouble.toString`.
pub(crate) fn xml_number(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    // `Math.round(x) == x` within the range of a long
    if value.fract() == 0.0
        && (-9.223_372_036_854_776e18..9.223_372_036_854_776e18).contains(&value)
    {
        return (value as i64).to_string();
    }
    java_double(value)
}

fn defined<const M: bool>(ctx: &Ctx<'_, M>, i: u32) -> bool {
    if let Node::Obj(id) | Node::FunctionObject(id) = ctx.node(i) {
        return expr::object_defined(ctx.c, id);
    }
    match ctx.e.tys[i as usize] {
        Ty::Text => ctx.text(i).is_some(),
        Ty::List(_) => ctx.list(i).is_some(),
        _ => match ctx.full(i).val {
            Val::N(x) => !x.is_nan(),
            // coordinates with an infinite part are those of the helper point
            // of a constant expression (`Text(1 / 0 + i)`, a free point that
            // keeps its coordinates); a dependent one is undefined, as
            // `AlgoDependentPoint` refuses an infinite coordinate
            Val::V(x, y) | Val::C(x, y) => {
                !x.is_nan()
                    && !y.is_nan()
                    && (x.is_finite() && y.is_finite()
                        || matches!(
                            ctx.node(i),
                            Node::Tuple(..) | Node::Polar(..) | Node::Bin(..) | Node::Un(..)
                        ) && super::super::logical::independent_coordinates(ctx, i))
            }
            Val::B(_, defined) => defined,
        },
    }
}

/// GeoFunction.conditionalLaTeX uses the plain LaTeX template for a
/// single condition. It preserves zero coefficients in the branch.
fn single_condition<const M: bool>(ctx: &Ctx<'_, M>, id: Id, substitute: bool) -> Option<String> {
    // A numeric integral can store a conditional tree, but its formula
    // must still show the integral command (appliedcalculus-texts-004).
    if ctx.c.kind(id) != Kind::Function || expand::is_secret(ctx.c, id) {
        return None;
    }
    let entry = expr::function_object_entry(ctx.c, id)?;
    let single = |e: &Entry| {
        if let Node::If(expr::IfMode::List, condition, body, expr::NONE) = e.nodes[e.root as usize]
        {
            if !matches!(e.nodes[body as usize], Node::If(..)) {
                return Some((condition, body));
            }
        }
        None
    };
    single(entry)?;
    let expanded = expand::calls_functions(ctx.c, entry)
        .then(|| expand::expanded(ctx.c, entry))
        .flatten();
    let entry = expanded.as_ref().unwrap_or(entry);
    let (condition, body) = single(entry)?;
    let nested = Ctx::<M> {
        meter: ctx.meter,
        ..Ctx::new(ctx.c, entry, &Env::None)
    };
    let format = Format {
        expanded: expanded.is_some(),
        ..Format::new(true)
    };
    let value = format.expression(&nested, body, substitute, 0)?;
    let test = format.expression(&nested, condition, substitute, 0)?;
    Some(format!(r"{value}, \;\;\;\; \left({test} \right)").replace(r"\questeq", "="))
}

fn describe<const M: bool>(ctx: &Ctx<'_, M>, op: TextOp, args: &[u32]) -> Option<String> {
    let input = args[0];
    let formula = op == TextOp::Formula;

    let id = match ctx.node(input) {
        Node::Obj(id) | Node::FunctionObject(id) => Some(id),
        _ => None,
    };
    let anchor = !formula
        && args
            .get(1)
            .is_some_and(|&i| ctx.e.tys[i as usize] == Ty::Vec);
    let substitute = args.get(1 + usize::from(anchor)).map_or(Some(true), |&i| {
        if let Val::B(value, true) = ctx.full(i).val {
            Some(value)
        } else {
            None
        }
    });
    let show_name = formula
        && args
            .get(2)
            .is_some_and(|&i| matches!(ctx.full(i).val, Val::B(true, _)));
    // AlgoText switches the flag after formatting its content.
    let format = Format {
        simplify_coefficients: formula && id.is_some_and(|id| ctx.c.kind(id) == Kind::FunctionNVar),
        simplify_unit_factors: formula,
        ..Format::new(formula || ctx.text_latex()).rounded(ctx.text_rounding)
    };
    let text_input = ctx.e.tys[input as usize] == Ty::Text;
    let anchor_defined = |i| match ctx.node(i) {
        Node::Obj(id) => ctx.c.stored_value(id).is_defined(),
        _ => defined(ctx, i),
    };
    if !formula && (anchor && !anchor_defined(args[1]) || !text_input && !defined(ctx, input)) {
        return None;
    }
    let Some(substitute) = substitute else {
        return formula.then(String::new);
    };
    if formula && args.get(2).is_some_and(|&i| !defined(ctx, i)) {
        return Some(String::new());
    }

    let mut value = if text_input {
        let text = ctx.text(input);
        let value = if formula {
            text.unwrap_or_default()
        } else {
            text?
        };
        if let Some(id) = id.filter(|&id| show_name && !ctx.c.label(id).starts_with('\0')) {
            if !ctx.text_is_latex(input) {
                return Some(String::new());
            }
            let table = matches!(ctx.c.def(id), Def::Expr(def)
                if matches!(expr::entry(ctx.c, def).nodes[expr::entry(ctx.c, def).root as usize],
                    Node::TextCmd(TextOp::Table, ..)));
            let value = if table {
                value.into_owned()
            } else {
                format.quoted(&value)
            };
            return Some(escape_percent(format!(
                r"{} \, = \,{value}",
                ctx.c.label(id)
            )));
        }
        value.into_owned()
    } else if let Some(id) = id {
        let special = if formula {
            format
                .cartesian_curve_formula(ctx, id, substitute)
                .or_else(|| single_condition(ctx, id, substitute))
        } else {
            None
        };
        special.or_else(|| format.object(ctx, input, id, substitute))?
    } else if substitute {
        format.value(ctx, input)?
    } else {
        format.expression(ctx, input, false, 0)?
    };

    if let Some(id) = id.filter(|&id| show_name && !ctx.c.label(id).starts_with('\0')) {
        let name = Format::label(ctx.c.label(id), true);
        value = match ctx.c.kind(id) {
            Kind::Function | Kind::FunctionNVar => {
                let entry = expr::function_object_entry(ctx.c, id);
                if entry.is_some_and(|e| e.tys.get(e.root as usize) == Some(&Ty::Bool)) {
                    format!(r"{name}\mathpunct{{:}}\,{value}")
                } else {
                    let variable = ctx.c.function_variable(id).unwrap_or("x, y");
                    format!(r"{name}\left({variable} \right)\, = \,{value}")
                }
            }
            Kind::Line | Kind::Circle | Kind::Conic | Kind::Ray => {
                format!(r"{name}\mathpunct{{:}}\,{value}")
            }
            _ => format!(r"{name}\, = \,{value}"),
        };
    }
    if format.latex {
        value = escape_percent(value);
    }
    Some(value)
}

/// `LatexVectorPrinter.printLaTeXVector`: a column, aligned on the decimal
/// point when every coordinate has one.
fn column(x: &str, y: &str) -> String {
    let (x, y) = if x.contains('.') && y.contains('.') {
        let align = |s: &str| s.replace('.', r"\hspace{-0.2em} &.");
        (align(x), align(y))
    } else {
        (x.to_owned(), y.to_owned())
    };
    format!(r"\left( \begin{{align}}{x} \\ {y} \end{{align}} \right)")
}

pub(super) fn escape_percent(value: String) -> String {
    if !value.contains('%') {
        return value;
    }
    let mut escaped = String::with_capacity(value.len());
    let mut previous = '\0';
    for ch in value.chars() {
        if ch == '%' && previous != '\\' {
            escaped.push('\\');
        }
        escaped.push(ch);
        previous = ch;
    }
    escaped
}

#[derive(Clone, Copy)]
struct Format {
    latex: bool,
    /// The formula of an input box
    /// (`deriveWithOmittedSpaceInCoefficientProducts`).
    input_box: bool,
    simplify_coefficients: bool,
    /// Omit unit multipliers while retaining zero terms.
    simplify_unit_factors: bool,
    keep_zero_terms: bool,
    /// The tree is an expanded one (`expand::expanded`): a call that stayed
    /// is of a function that keeps its tree secret.
    expanded: bool,
    rounding: Option<TextRounding>,
    /// `StringTemplate.xmlTemplate`: numbers as `MyDouble.toString`,
    /// commands in square brackets and the extensive brackets of
    /// `useExtensiveBrackets`.
    xml: bool,
    /// Keep the numeric literals of conditions and dynamic colours.
    style_xml: bool,
    /// AnimationStepModel preserves integer and exponent spellings.
    slider_step: bool,
    /// The editor also keeps the original digits of a decimal.
    edit_definition: bool,
    /// The test template uses XML syntax with localized commands and fewer brackets.
    xml_test: bool,
    /// The value a local variable (by its depth) prints as, inside the sum
    /// of a function over it.
    local: Option<(u32, f64)>,
}

pub(super) fn object_value<const M: bool>(ctx: &Ctx<'_, M>, id: Id, latex: bool) -> Option<String> {
    Format::new(latex)
        .rounded(ctx.text_rounding)
        .object_value(ctx, id)
}

/// The printed argument of CmdFunction, with labels kept as written.
pub(crate) fn parameter_expression(c: &crate::Construction, source: &str) -> Option<String> {
    let entry = if let Some(parsed) = expr::parse_text(c, source) {
        Entry::new(c, parsed, false)
    } else {
        // CmdFunction prints this argument before resolving names. Keep
        // otherwise unresolved names as variables in that spelling.
        use expr::lex::Tok;
        let tokens = expr::lex::tokens(source).ok()?;
        let mut names = Vec::new();
        for token in &tokens {
            if let Tok::Name { text, call: false } = &token.tok {
                if c.id(text).is_none() && !names.contains(&text.as_str()) {
                    names.push(text.as_str());
                }
            }
        }
        if names.is_empty() || names.len() > 16 {
            return None;
        }
        let mut entry = Entry::new(c, expr::parse::parse_system(c, source, &names).ok()?, false);
        entry.variable = Some(expr::Variable::Named(names.join(", ").into()));
        entry
    };
    let meter = expr::eval::Lists::new(Vec::new());
    let ctx = Ctx::<true> {
        meter: Some(&meter),
        ..Ctx::new(c, &entry, &Env::None)
    };
    let text = Format::new(false)
        .rounded(c.document_text_rounding())
        .expression(&ctx, entry.root, false, 0)?;
    (!meter.over() && text.len() <= MAX_TEXT_BYTES).then_some(text)
}

pub(super) fn list_value<const M: bool>(ctx: &Ctx<'_, M>, i: u32, latex: bool) -> Option<String> {
    Format::new(latex)
        .rounded(ctx.text_rounding)
        .list(ctx, ctx.member_tests(i), 0)
}

pub(super) fn coordinates(x: f64, y: f64, latex: bool, rounding: Option<TextRounding>) -> String {
    let format = Format::new(latex).rounded(rounding);
    format.pair(&format.number(x), &format.number(y))
}

/// A complex number as a value: `GeoVec2D.toString` in the style
/// `COORD_COMPLEX`.
pub(super) fn complex_coordinates(
    x: f64,
    y: f64,
    latex: bool,
    rounding: Option<TextRounding>,
) -> String {
    Format::new(latex).rounded(rounding).complex_value(x, y)
}

/// A point or a vector in the coordinate style `style` (`GeoVec2D.toString`).
pub(super) fn styled_coordinates(
    x: f64,
    y: f64,
    style: crate::algo::point::CoordMode,
    latex: bool,
) -> String {
    Format::new(latex).point(x, y, Some(style))
}

impl Format {
    fn new(latex: bool) -> Self {
        Self {
            latex,
            input_box: false,
            simplify_coefficients: false,
            simplify_unit_factors: false,
            keep_zero_terms: false,
            expanded: false,
            rounding: None,
            xml: false,
            style_xml: false,
            slider_step: false,
            edit_definition: false,
            xml_test: false,
            local: None,
        }
    }

    /// The XML template, which never simplifies coefficients.
    fn xml() -> Self {
        Self {
            xml: true,
            ..Self::new(false)
        }
    }

    fn test() -> Self {
        Self {
            xml: true,
            xml_test: true,
            ..Self::new(false)
        }
    }

    /// The numbers in the rounding of a text, when it has its own.
    fn rounded(self, rounding: Option<TextRounding>) -> Self {
        Self { rounding, ..self }
    }

    fn angle(self, value: f64) -> String {
        super::format_angle_in(value, self.rounding)
    }

    fn parenthesize(self, value: impl std::fmt::Display) -> String {
        if self.latex {
            format!(r"\left({value} \right)")
        } else {
            format!("({value})")
        }
    }

    fn pair(self, x: &str, y: &str) -> String {
        let separator = if self.latex { r",\;" } else { ", " };
        self.parenthesize(format_args!("{x}{separator}{y}"))
    }

    /// A command uses square brackets in the nonlocalized XML template.
    fn command(self, name: &str, args: &[String]) -> String {
        if self.xml && !self.xml_test {
            format!("{name}[{}]", args.join(", "))
        } else {
            self.function(name, args)
        }
    }

    /// A built-in or user function, always in round brackets.
    fn function(self, name: &str, args: &[String]) -> String {
        format!("{name}{}", self.parenthesize(args.join(", ")))
    }

    fn label(label: &str, latex: bool) -> String {
        if latex {
            label.replace('$', r"\$")
        } else {
            label.to_owned()
        }
    }

    fn number(self, x: f64) -> String {
        if self.xml {
            return xml_number(x);
        }
        match x {
            f64::INFINITY if self.latex => r"\infty".into(),
            f64::NEG_INFINITY if self.latex => r"-\infty".into(),
            _ => match self.rounding {
                Some(rounding) => super::rounding::number(x, self.latex, rounding),
                None => format_number_with_template(x, self.latex),
            },
        }
    }

    fn vector(self, x: f64, y: f64) -> String {
        let (x, y) = (self.number(x), self.number(y));
        if self.latex {
            column(&x, &y)
        } else {
            self.pair(&x, &y)
        }
    }

    /// The sign `i` prints with: `ί`, or `i` in LaTeX.
    fn imaginary(self) -> &'static str {
        if self.latex {
            "i"
        } else {
            "\u{3af}"
        }
    }

    /// `Kernel.formatSignedCoefficient`: `- ` and `+ ` for the unit, otherwise
    /// the signed number.
    fn signed_coefficient(self, x: f64) -> String {
        if x == -1.0 {
            return "- ".into();
        }
        if x == 1.0 {
            return "+ ".into();
        }
        // `Kernel.formatSigned`
        if x >= 0.0 {
            format!("+ {}", self.number(x))
        } else {
            format!("- {}", self.number(-x))
        }
    }

    /// `GeoVec2D.toString` of a complex number: `(x + yί)`, in whatever
    /// coordinate style the number came about; the imaginary unit itself is
    /// its sign only.
    pub(super) fn complex_value(self, x: f64, y: f64) -> String {
        if x == 0.0 && y == 1.0 {
            return self.imaginary().into();
        }
        let coefficient = if y == -1.0 {
            "- ".to_owned()
        } else if y == 1.0 {
            "+ ".to_owned()
        } else {
            self.signed_coefficient(y)
        };
        self.parenthesize(format_args!(
            "{} {coefficient}{}",
            self.number(x),
            self.imaginary()
        ))
    }

    /// `GeoPoint.buildValueString` in the style `COORD_COMPLEX`: the real
    /// part and the signed imaginary coefficient, without brackets; a zero
    /// real part is left out, and the unit is not printed as a coefficient.
    fn complex_point(self, x: f64, y: f64) -> String {
        let mut out = String::new();
        if x != 0.0 {
            out.push_str(&self.number(x));
            out.push(' ');
            out.push_str(&self.signed_coefficient(y));
        } else if y != 1.0 {
            if y == -1.0 {
                out.push('-');
            } else {
                out.push_str(&self.number(y));
            }
        }
        out.push_str(self.imaginary());
        out
    }

    fn point(self, x: f64, y: f64, style: Option<crate::algo::point::CoordMode>) -> String {
        use crate::algo::point::CoordMode;
        match style {
            Some(CoordMode::Complex) => self.complex_point(x, y),
            // `GeoPoint.buildValueString` in the style `COORD_POLAR`:
            // `(r; φ°)`
            Some(CoordMode::Polar) => {
                let angle = y.atan2(x);
                let angle = if angle.abs().to_degrees() < crate::tol::STANDARD_PRECISION {
                    0.0
                } else {
                    angle.rem_euclid(std::f64::consts::TAU)
                };
                self.parenthesize(format_args!(
                    "{}; {}",
                    self.number(crate::expr::eval::length(x, y)),
                    self.angle(angle)
                ))
            }
            _ => self.pair(&self.number(x), &self.number(y)),
        }
    }

    /// An object's value; a point in the style `COORD_COMPLEX` is a
    /// complex number.
    fn shown_complex(
        self,
        kind: Kind,
        value: Value,
        style: Option<crate::algo::point::CoordMode>,
    ) -> String {
        match value {
            // a vector prints in its coordinate style too (`GeoVec2D`)
            // `GeoVector.buildLatexString` writes the polar form without
            // `\left(`
            Value::Vector { x, y }
                if self.latex && style == Some(crate::algo::point::CoordMode::Polar) =>
            {
                Format::new(false).rounded(self.rounding).point(x, y, style)
            }
            Value::Point { x, y } | Value::Vector { x, y } if style.is_some() => {
                self.point(x, y, style)
            }
            value => self.shown(kind, value),
        }
    }

    fn shown(self, kind: Kind, value: Value) -> String {
        match value {
            Value::Point { x, y } => self.pair(&self.number(x), &self.number(y)),
            Value::Vector { x, y } => self.vector(x, y),
            Value::Circle { cx, cy, r } => self.circle(cx, cy, r),
            Value::Line { a, b, c } | Value::Ray { a, b, c, .. } => self.line(a, b, c, None),
            Value::Number(value) if kind == Kind::Angle => self.angle(value),
            Value::Number(value) => self.number(value),
            // `GeoConicPart.toValueString`: the number in the template
            Value::Arc { length: value } | Value::Sector { area: value } => self.number(value),
            _ => format_value(value),
        }
    }

    fn value<const M: bool>(self, ctx: &Ctx<'_, M>, i: u32) -> Option<String> {
        match ctx.e.tys[i as usize] {
            Ty::Complex => {
                // `Text(1 + i)`: the command makes a helper point of a
                // complex argument, and the text is its value
                let Val::C(x, y) = ctx.full(i).val else {
                    return Some("?".into());
                };
                Some(if x.is_finite() && y.is_finite() || defined(ctx, i) {
                    self.complex_point(x, y)
                } else {
                    "?".into()
                })
            }
            Ty::Vec => {
                let Val::V(x, y) = ctx.full(i).val else {
                    return Some("?".into());
                };
                Some(if matches!(ctx.node(i), Node::Vector(_)) {
                    self.vector(x, y)
                } else if x.is_finite() && y.is_finite() || defined(ctx, i) {
                    self.pair(&self.number(x), &self.number(y))
                } else {
                    "?".into()
                })
            }
            Ty::Num(1) => {
                let value = ctx.full_number(i);
                Some(if value.is_finite() {
                    self.angle(value)
                } else {
                    self.number(value)
                })
            }
            Ty::Num(_) => Some(self.number(ctx.full_number(i))),
            Ty::List(_) => self.list(ctx, ctx.list(i), 0),
            _ => Some(ctx.value_string(i)),
        }
    }

    fn object<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        input: u32,
        id: Id,
        substitute: bool,
    ) -> Option<String> {
        let kind = ctx.c.kind(id);
        let value = ctx.c.value(id);
        let def = ctx.c.def(id);
        // GeoLocusStroke uses its stored Bézier definition for either flag.
        if def == Def::PenStroke {
            return self.object_value(ctx, id);
        }
        match (kind, def) {
            // neither has a definition or a formula
            (Kind::Button | Kind::Image, _) => return Some(String::new()),
            (_, Def::InputBox(link))
                if !substitute && (link.is_some() || ctx.c.input_box_link(id).is_none()) =>
            {
                let link = link.map(|link| self.argument_label(ctx.c, link));
                return Some(self.command("InputBox", &Vec::from_iter(link)));
            }
            _ => {}
        }
        if let Some(entry) = ctx.c.assigned_function(id).filter(|_| value.is_defined()) {
            return self.assigned_function_text(ctx, entry, substitute);
        }
        if !substitute
            && (matches!(def, Def::Equation(_))
                || self.latex
                    && matches!(def, Def::ImplicitCurve(_))
                    && ctx.c.equation_form(id) == Some(&crate::kernel::EquationForm::User))
        {
            return self.user_equation::<M>(ctx.c, id, ctx.meter, false);
        }
        // the definition of a dependent vector, its coordinates in a column
        // (`GeoVector.getColumnLaTeXfromExpression`)
        if !substitute && self.latex && kind == Kind::Vector && !def.is_free() {
            if let Def::Expr(def) = def {
                let entry = expr::entry(ctx.c, def);
                let nested = Ctx { e: entry, ..*ctx };
                if let Node::Tuple(x, y) = entry.nodes[entry.root as usize] {
                    let x = self.expression(&nested, x, false, 0)?;
                    let y = self.expression(&nested, y, false, 0)?;
                    return Some(column(&x, &y));
                }
                return self.expression(&nested, entry.root, false, 0);
            }
        }
        if !substitute && (!self.latex || self.input_box || kind != Kind::Vector) {
            if let Some(call) = self.command_source(ctx, input, id) {
                return Some(call);
            }
            if let Def::Expr(def) = def {
                let entry = expr::entry(ctx.c, def);
                let nested = Ctx { e: entry, ..*ctx };
                return self.expression(&nested, entry.root, substitute, 0);
            }
            if let Some(source) = ctx.c.construction_source(id) {
                return self.source(ctx, source, 0);
            }
            if let Some(formula) = self.command_definition(ctx, def) {
                return Some(formula);
            }
        }
        if kind.is_number() && !value.is_defined() {
            return Some(self.number(expr::relation_number(ctx.c, id)));
        }
        if substitute {
            if let Some(exact) = ctx.symbolic_text_value(id, self.latex) {
                return Some(exact);
            }
        }
        if kind == Kind::List {
            return self.list(ctx, ctx.list(input), 0);
        }
        self.object_value(ctx, id)
    }

    fn assigned_function_text<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        entry: &Entry,
        substitute: bool,
    ) -> Option<String> {
        let expanded = expand::calls_functions(ctx.c, entry)
            .then(|| expand::expanded(ctx.c, entry))
            .flatten();
        let format = Self {
            expanded: expanded.is_some(),
            ..self
        };
        format.entry_value::<M>(
            ctx.c,
            expanded.as_ref().unwrap_or(entry),
            ctx.meter,
            substitute,
        )
    }

    /// The call that made `id` (see [`Construction::command_source`]), when
    /// the kernel prints no definition of its own: where its expression
    /// prints as the value.
    fn command_source<const M: bool>(self, ctx: &Ctx<'_, M>, input: u32, id: Id) -> Option<String> {
        // a saved command keeps its call as the construction source
        let typed = ctx.c.command_source(id);
        let saved = || {
            let shown = !matches!(
                ctx.c.kind(id),
                Kind::Function | Kind::FunctionNVar | Kind::Curve | Kind::Text
            );
            ctx.c.construction_source(id).filter(|source| {
                shown
                    && crate::script::split_call(source).is_some_and(|(name, _)| {
                        name.starts_with(|ch: char| ch.is_ascii_uppercase())
                    })
            })
        };
        let call = typed.or_else(saved)?;
        let (name, args) = crate::script::split_call(call)?;
        // a built-in function is an operation that prints its own form
        if expr::names::is_builtin(name) {
            return None;
        }
        // a copy of a list element prints its command (`AlgoListElement`)
        let entry = match ctx.c.def(id) {
            Def::Expr(def) => Some(expr::entry(ctx.c, def)),
            _ => None,
        };
        if let Some(entry) = entry.filter(|entry| !entry.copies_element()) {
            let nested = Ctx { e: entry, ..*ctx };
            let printed = self.expression(&nested, entry.root, false, 0);
            let value = if ctx.c.kind(id) == Kind::List {
                self.list(ctx, ctx.list(input), 0)
            } else {
                self.object_value(ctx, id)
            };
            if printed != value {
                return None;
            }
        }
        // an argument may read the local variable another names
        // (`Sequence(k^2, k, 1, 5)`)
        let local = |arg: &str| {
            args.iter()
                .filter(|v| crate::script::is_identifier(v) && ctx.c.id(v).is_none())
                .find_map(|&v| {
                    let parsed = expr::parse::parse_parameter(ctx.c, arg, v).ok()?;
                    let mut entry = Entry::new(ctx.c, parsed, false);
                    entry.curve_parameter = Some(v.into());
                    let nested = Ctx {
                        e: &entry,
                        env: &Env::None,
                        ..*ctx
                    };
                    self.expression(&nested, entry.root, false, 0)
                })
        };
        let args = args
            .iter()
            .map(|arg| match expr::parse::parse(ctx.c, arg) {
                Err(_) => local(arg).or_else(|| self.source(ctx, arg, 1)),
                Ok(_) => self.source(ctx, arg, 1),
            })
            .collect::<Option<Vec<_>>>()?;
        // `CmdJoin` reads several lists as one list of them
        if name == "Join" && args.len() > 1 {
            // a saved file prints the list with the LaTeX list separator
            let separator = if self.latex && typed.is_none() {
                r",\;"
            } else {
                ", "
            };
            let list = args.join(separator);
            let list = if self.latex {
                format!(r"\left\{{{list}\right\}}")
            } else {
                format!("{{{list}}}")
            };
            return Some(self.command(name, &[list]));
        }
        Some(self.command(name, &args))
    }

    fn command_definition<const M: bool>(self, ctx: &Ctx<'_, M>, def: Def) -> Option<String> {
        let print = |id| {
            let label = ctx.c.label(id);
            if label.starts_with('\0') {
                self.shown(ctx.c.kind(id), ctx.c.value(id))
            } else {
                Self::label(label, self.latex)
            }
        };
        let (name, a, b) = match def {
            Def::Line(a, b) => ("Line", a, b),
            Def::Segment(a, b) => ("Segment", a, b),
            Def::Midpoint(a, b) => ("Midpoint", a, b),
            Def::Distance(a, b) => ("Distance", a, b),
            Def::CircleThrough { center, through } => ("Circle", center, through),
            Def::CircleRadius { center, radius } => ("Circle", center, radius),
            Def::IntersectLines(a, b) => ("Intersect", a, b),
            Def::Parallel { through, to } => ("Line", through, to),
            Def::Perpendicular { through, to } => ("PerpendicularLine", through, to),
            Def::Vector(VectorDef::Between(a, b)) => ("Vector", a, b),
            Def::Vector(VectorDef::RayPoints(a, b) | VectorDef::RayVector(a, b)) => ("Ray", a, b),
            Def::Vector(VectorDef::Position(a)) => {
                return Some(self.command("Vector", &[print(a)]))
            }
            Def::Polygon(PolygonDef::Regular { a, b, n }) => {
                let n = match n {
                    Count::Literal(n) => self.number(n),
                    Count::Object(id) => print(id),
                };
                return Some(self.command("Polygon", &[print(a), print(b), n]));
            }
            Def::Polygon(PolygonDef::Polygon(ids)) => {
                let args = ctx
                    .c
                    .list(ids)
                    .iter()
                    .copied()
                    .map(print)
                    .collect::<Vec<_>>();
                return Some(self.command("Polygon", &args));
            }
            _ => return None,
        };
        Some(self.command(name, &[print(a), print(b)]))
    }

    fn list<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        run: Option<(u32, u32)>,
        depth: u32,
    ) -> Option<String> {
        let Some((start, len)) = run else {
            return Some("?".into());
        };
        let mut value = String::new();
        self.write_list(ctx, start, len, depth, &mut value)?;
        Some(value)
    }

    fn write_list<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        start: u32,
        len: u32,
        depth: u32,
        out: &mut String,
    ) -> Option<()> {
        if depth > expr::parse::MAX_DEPTH || ctx.stop(u64::from(len)) {
            return None;
        }
        let lists = ctx.lists?;
        // a list of non-empty lists of one length is a matrix in LaTeX
        // (`MyList.isMatrix`, `toMatrixString`)
        if self.latex && len != 0 {
            let rows = (0..len)
                .map(|i| lists.read(ctx.c, start + i).run())
                .collect::<Option<Vec<_>>>();
            if let Some(rows) = rows {
                let cols = rows[0].1;
                // a list of empty lists is no matrix, nor is one with a
                // list inside a row
                let matrix = cols != 0
                    && rows.iter().all(|&(_, n)| n == cols)
                    && !rows
                        .iter()
                        .any(|&(s, n)| (s..s + n).any(|k| lists.read(ctx.c, k).run().is_some()));
                if matrix {
                    self.append(
                        out,
                        &format!(r"\left(\begin{{array}}{{{}}}", "r".repeat(cols as usize)),
                    )?;
                    for &(s, _) in &rows {
                        for j in 0..cols {
                            if j != 0 {
                                self.append(out, "&")?;
                            }
                            self.write_slot(ctx, &lists.read(ctx.c, s + j), depth + 1, out)?;
                        }
                        self.append(out, r"\\")?;
                    }
                    return self.append(out, r" \end{array}\right)");
                }
            }
        }
        let (left, sep, right) = if self.latex {
            (r"\left\{", r",\;", r"\right\}")
        } else {
            ("{", ", ", "}")
        };
        out.push_str(left);
        for i in 0..len {
            if i != 0 {
                out.push_str(sep);
            }
            let slot = lists.read(ctx.c, start + i);
            if let Some((s, n)) = slot.run() {
                self.write_list(ctx, s, n, depth + 1, out)?;
            } else {
                self.write_slot(ctx, &slot, depth, out)?;
            }
        }
        self.append(out, right)
    }

    /// One element of a list that is not a list, as a value.
    fn write_slot<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        slot: &Slot,
        depth: u32,
        out: &mut String,
    ) -> Option<()> {
        if depth > expr::parse::MAX_DEPTH {
            return None;
        }
        let text = if let Some(text) = slot.text_value() {
            self.quoted(text)
        } else if let Some(id) = slot.object_id().filter(|_| slot.value.is_defined()) {
            self.object_value(ctx, id)?
        } else if let Some(entry) = slot.function_tree() {
            let format = Self {
                keep_zero_terms: self.keep_zero_terms || slot.kind == Kind::FunctionNVar,
                ..self
            };
            format.entry_value::<M>(ctx.c, entry, ctx.meter, true)?
        } else if matches!(slot.value, Value::Conic { .. }) {
            self.conic_equation(&slot.conic(ctx.c)?)
        } else if slot.kind == Kind::Text {
            self.quoted("")
        } else {
            self.shown_complex(
                slot.kind,
                slot.shown(),
                slot.complex
                    .then_some(crate::algo::point::CoordMode::Complex),
            )
        };
        if ctx.stop(text.len() as u64) {
            return None;
        }
        self.append(out, &text)
    }

    fn append(self, out: &mut String, value: &str) -> Option<()> {
        if out.len().saturating_add(value.len()) > MAX_TEXT_BYTES {
            return None;
        }
        out.push_str(value);
        Some(())
    }

    fn quoted(self, text: &str) -> String {
        if self.latex {
            if !text.contains('/') && (text.contains(['\\', '_']) || text.contains("^{")) {
                format!("“{text}”")
            } else {
                format!(r"\text{{“{text}”}}")
            }
        } else {
            format!("\"{text}\"")
        }
    }
}

#[cfg(test)]
mod tests;
