//! Runs the verified upstream t-pairs through `geo-kernel`.
//!
//! `golden/t-pairs/verified.jsonl` records, for every step of the upstream
//! kernel tests (`t`, `tRound`, `add` calls), what GeoGebra returned when
//! the harness replayed the method: the outputs with their labels, the
//! string of the template the upstream helper compares, and the structured
//! object of `golden/SCHEMA.md`. This module replays each method on a fresh
//! construction and compares every step:
//!
//! - by value: the structured object, through the golden comparison rules
//!   (tolerance 1e-9), and
//! - by string: GeoGebra's output string where this crate's GeoGebra-style
//!   text formatting covers the type (numbers, points, vectors, booleans,
//!   segments and lists of these; expressions need an expression printer
//!   that does not exist yet).
//!
//! Steps that do not pass are listed in `t-pairs-gaps.toml` with a category
//! and the exact outputs that disagree. The test fails when an unlisted step
//! fails and when a listed gap starts passing (or changes category), so an
//! entry can neither hide a new disagreement nor go stale.
//!
//! Passing steps are not all one kind, and the report says which: a step
//! whose outputs were compared by value, a literal assignment that only
//! exercises the parser, an input both GeoGebra and the kernel run without
//! creating anything, an input both refuse, and a step of a method whose
//! replay context is incomplete. The compared-value count is the headline.

use crate::compare::{
    compare_arc, compare_conic, compare_extra, compare_list, compare_locus, compare_sampled,
};
use crate::model::Expected;
use geo_app_core::views::ViewId;
use geo_app_core::workbench::Workbench;
use geo_kernel::algo::lines::LineDef;
use geo_kernel::algo::measure::segment_length;
use geo_kernel::kernel::EquationForm;
use geo_kernel::{script, Construction, Def, Id, Kind, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// A verified t-pair file entry: either the header or one step.
#[derive(Deserialize)]
#[serde(untagged)]
enum Line {
    Header {
        #[allow(dead_code)]
        generator: String,
        #[allow(dead_code)]
        upstream_commit: String,
        #[allow(dead_code)]
        source: String,
    },
    Step(Box<Pair>),
}

/// One replayed `t`/`tRound`/`add` step with GeoGebra's verified answer.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    /// `file:line` of the upstream call, unique across the file.
    pub id: String,
    pub test: Option<String>,
    #[allow(dead_code)]
    pub call: String,
    pub input: String,
    pub template: String,
    pub context_complete: bool,
    #[serde(default)]
    pub expected: Option<Vec<String>>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub matches_expected: Option<bool>,
    #[serde(default)]
    #[allow(dead_code)]
    pub note: Option<String>,
    pub outputs: Vec<Output>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    #[serde(default)]
    pub label: Option<String>,
    /// GeoGebra class name, `GeoPoint`, `GeoList`, ...
    pub class: String,
    /// The string of the template the upstream helper compares.
    pub string: String,
    /// The structured snapshot object, `None` when the schema has no type
    /// for the class (or the object left the plane z = 0).
    #[serde(default)]
    pub object: Option<serde_json::Value>,
    /// Omitted by the original schema 2 recordings.
    #[serde(default)]
    pub schema: Option<u32>,
    /// Why `object` is `None`, when the harness recorded a reason.
    #[serde(default)]
    #[allow(dead_code)]
    pub unsupported: Option<String>,
}

/// One upstream test method: a fresh construction and its steps in order.
pub struct Method {
    pub file: String,
    pub test: Option<String>,
    pub steps: Vec<Pair>,
}

/// Reads and groups the verified pairs. The methods are the runs of lines
/// with the same file and test name, in file order.
pub fn load(text: &str) -> Result<Vec<Method>, String> {
    let mut methods: Vec<Method> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let parsed: Line = serde_json::from_str(line)
            .map_err(|e| format!("{}: {e}", line.chars().take(60).collect::<String>()))?;
        let Line::Step(pair) = parsed else {
            continue;
        };
        let (file, _) = pair
            .id
            .split_once(':')
            .ok_or_else(|| format!("id `{}` has no `file:line` form", pair.id))?;
        let file = file.to_string();
        let same = methods
            .last()
            .is_some_and(|m| m.file == file && m.test == pair.test);
        if !same {
            methods.push(Method {
                file,
                test: pair.test.clone(),
                steps: Vec::new(),
            });
        }
        methods.last_mut().unwrap().steps.push(*pair);
    }
    Ok(methods)
}

/// Formats a scalar as the XML template writes it.
fn ggb_double(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into();
    }
    const LONG_LIMIT: f64 = 9_223_372_036_854_775_808.0;
    if value.fract() == 0.0 && (-LONG_LIMIT..LONG_LIMIT).contains(&value) {
        return (value as i64).to_string();
    }
    if (0.001..1e7).contains(&value.abs()) {
        return value.to_string();
    }
    let scientific = format!("{value:E}");
    let (mantissa, exponent) = scientific.split_once('E').expect("an exponent");
    let point = if mantissa.contains('.') { "" } else { ".0" };
    format!("{mantissa}{point}E{exponent}")
}

/// The decimal places a number prints with: five in the edit template,
/// else the construction's print decimals (two unless a profile sets them).
fn print_places(c: &Construction, template: &str) -> usize {
    match (template, c.number_rounding()) {
        ("edit", _) => 5,
        (_, geo_kernel::kernel::control::NumberRounding::Decimals(places)) => {
            places.min(15) as usize
        }
        _ => 2,
    }
}

/// The print decimals a recorded file's profile sets (`TPairs.Profile`):
/// `SYMBOLIC_10` for `FractionTest`.
fn profile_print_decimals(file: &str) -> Option<u32> {
    (file == "arithmetic/FractionTest.java").then_some(10)
}

/// Whether a recorded file's profile evaluates symbolically
/// (`TPairs.Profile.SYMBOLIC` and `SYMBOLIC_10`).
fn profile_symbolic(file: &str) -> bool {
    matches!(
        file,
        "arithmetic/FractionTest.java"
            | "arithmetic/SurdTest.java"
            | "geokernel/SymbolicNumbersTest.java"
    )
}

fn display_number(value: f64, template: &str, places: usize) -> String {
    if template == "xml" {
        return ggb_double(value);
    }
    if value.is_nan() {
        return "?".into();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "\u{221e}"
        } else {
            "-\u{221e}"
        }
        .into();
    }
    if value.abs() >= (1u64 << 53) as f64 {
        let scientific = format!("{value:.14e}");
        let (mantissa, exponent) = scientific.split_once('e').expect("an exponent");
        let digits = [
            '\u{2070}', '\u{00b9}', '\u{00b2}', '\u{00b3}', '\u{2074}', '\u{2075}', '\u{2076}',
            '\u{2077}', '\u{2078}', '\u{2079}',
        ];
        let exponent: String = exponent
            .bytes()
            .map(|digit| digits[(digit - b'0') as usize])
            .collect();
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        return format!("{mantissa} \u{22c5} 10{exponent}");
    }
    let fixed = format!("{value:.places$}");
    let rounded = fixed.trim_end_matches('0').trim_end_matches('.');
    if rounded == "-0" { "0" } else { rounded }.into()
}

/// The explicit fit equation in the XML template at the harness's default
/// two-decimal setting. Display precision controls which terms are omitted,
/// while retained coefficients are printed with their full precision.
fn xml_fit_equation(a: f64, b: f64, c: f64) -> Option<String> {
    let finite = if b.abs() < geo_kernel::tol::STANDARD_PRECISION {
        (-c / a).is_finite()
    } else {
        (-a / b).is_finite() && (-c / b).is_finite()
    };
    finite.then(|| geo_kernel::equation::explicit_line([a, b, c], false, &ggb_double))
}

fn object_template(c: &Construction, id: Id, template: &str) -> Option<String> {
    use geo_kernel::algo::charts::ChartMark;
    if matches!(c.def(id), geo_kernel::Def::Analysis(_)) && c.kind(id) == Kind::Circle {
        return Some(geo_kernel::equation::conic_equation(
            &c.conic(id)?,
            &|value| display_number(value, template, print_places(c, template)),
        ));
    }
    if let Some([keys, values]) = c.data_function_points(id) {
        if template != "xml" {
            return Some("DataFunction[x]".into());
        }
        let list = |cells: Vec<f64>| {
            let cells: Vec<_> = cells.into_iter().map(ggb_double).collect();
            cells.join(", ")
        };
        return Some(format!(
            "DataFunction[{{{}}}, {{{}}},x]",
            list(keys),
            list(values)
        ));
    }
    if template == "xml" && c.kind(id) == Kind::Function {
        let marks = &c.chart(id)?.marks;
        if marks.len() >= 16_384 {
            return None;
        }
        let ChartMark::Segment([start, _]) = *marks.first()? else {
            return None;
        };
        let mut vertices = vec![start];
        for mark in marks {
            let ChartMark::Segment([_, end]) = *mark else {
                return None;
            };
            vertices.push(end);
        }
        let values = |abscissa| {
            vertices
                .iter()
                .map(|&(x, y)| ggb_double(if abscissa { x } else { y }))
                .collect::<Vec<_>>()
                .join(", ")
        };
        return Some(format!(
            "DataFunction[{{{}}}, {{{}}},x]",
            values(true),
            values(false)
        ));
    }
    None
}

fn display_angle(value: f64, template: &str, places: usize) -> Option<String> {
    let degrees = value.to_degrees();
    let nearest = (degrees * 1e8).round() / 1e8;
    let degrees = if (nearest - degrees).abs() < 1e-12 {
        nearest
    } else {
        degrees
    };
    let unit = if template == "xml" { "*°" } else { "°" };
    Some(format!(
        "{}{unit}",
        display_number(degrees, template, places)
    ))
}

/// Renders a supported value in the template used to record the pair.
pub fn value_string(c: &Construction, id: Id, template: &str) -> Option<String> {
    let value = c.value(id);
    let places = print_places(c, template);
    let number = |v| display_number(v, template, places);
    let text = |x: f64, y: f64| {
        let (x, y) = (number(x), number(y));
        Some(format!("({x}, {y})"))
    };
    // `ToComplex` and `ToPolar` only change how the point prints
    // (`GeoPoint.buildValueString`)
    if let Some(mode) = c.coordinate_mode(id) {
        if let (Value::Point { x, y }, true) = (
            &value,
            mode != geo_kernel::algo::point::CoordMode::Cartesian,
        ) {
            return styled_point(*x, *y, mode);
        }
    }
    match c.kind(id) {
        Kind::PenStroke => return Some(stroke_string(c.stroke(id))),
        Kind::Button => return Some(String::new()),
        Kind::InputBox => return Some(c.input_box_value_text(id).into_owned()),
        Kind::Locus if template == "xml" => {
            return c.template_value_string(id, geo_kernel::kernel::text::ValueTemplate::Xml);
        }
        Kind::PieChart => return Some("PieChart".into()),
        _ => {}
    }
    match (&value, c.kind(id)) {
        (Value::Undefined, kind) => match kind {
            Kind::Number if template != "xml" => Some("?".into()),
            Kind::Number => Some("NaN".into()),
            Kind::Point | Kind::Vector if template == "edit" => Some("(?, ?)".into()),
            Kind::Point | Kind::Vector => Some("(NaN, NaN)".into()),
            // an undefined function or line prints the undefined sign too
            Kind::Boolean
            | Kind::List
            | Kind::Function
            | Kind::Line
            | Kind::Circle
            | Kind::Conic => Some("?".into()),
            // `GeoFunctionNVar.toValueString` prints its tree while it has one
            Kind::FunctionNVar if template == "xml" => {
                c.template_value_string(id, geo_kernel::kernel::text::ValueTemplate::Xml)
            }
            Kind::FunctionNVar => Some("?".into()),
            // an undefined implicit curve prints its typed equation, `?`
            // without one (`GeoImplicitCurve.toOutputValueString`)
            Kind::ImplicitCurve if template == "xml" => {
                c.template_value_string(id, geo_kernel::kernel::text::ValueTemplate::Xml)
            }
            Kind::Text => Some(String::new()),
            _ => None,
        },
        (Value::Number(n), Kind::Angle) => display_angle(*n, template, places),
        (Value::Number(n), Kind::Number) if template == "xml" => Some(
            c.template_value_string(id, geo_kernel::kernel::text::ValueTemplate::Xml)
                .unwrap_or_else(|| number(*n)),
        ),
        (Value::Number(n), Kind::Number) if template == "algebra" => Some(
            c.symbolic_value_string(id, geo_kernel::kernel::text::ValueTemplate::Algebra)
                .unwrap_or_else(|| number(*n)),
        ),
        (Value::Number(n), _) => Some(number(*n)),
        (Value::Point { x, y }, _) => text(*x, *y),
        (Value::Vector { x, y }, _) => text(*x, *y),
        (Value::Bool(b), _) => Some(b.to_string()),
        (Value::Text, _) => c.text(id).map(str::to_owned),
        (Value::Segment { x1, y1, x2, y2 }, _) => Some(number(segment_length(*x1, *y1, *x2, *y2))),
        (Value::Polygon { area }, _) | (Value::Sector { area }, _) => Some(number(area.abs())),
        (Value::PolyLine { length }, _) | (Value::Arc { length }, _) => Some(number(*length)),
        (Value::Line { .. }, Kind::Line)
            if template == "xml"
                && c.is_parametric_line(id)
                && c.equation_form(id) == Some(&EquationForm::User) =>
        {
            c.template_value_string(id, geo_kernel::kernel::text::ValueTemplate::Xml)
        }
        (Value::Line { a, b, c: offset }, Kind::Line)
            if template == "xml"
                && matches!(c.def(id), Def::Lines(LineDef::Fit { .. }))
                && matches!(c.equation_form(id), Some(EquationForm::Explicit)) =>
        {
            xml_fit_equation(*a, *b, *offset)
        }
        (_, Kind::List) => {
            let list = c.elements(id)?;
            // Anonymous line copies have no source object to format. Use
            // the kernel's XML list printer for their stored coefficients.
            if template == "xml"
                && list.len() <= 16_384
                && list.iter().enumerate().any(|(i, item)| {
                    matches!(
                        item,
                        geo_kernel::expr::Element::Value(Kind::Line, Value::Line { .. })
                    ) && list.object_at(i).is_none()
                })
            {
                return c.template_value_string(id, geo_kernel::kernel::text::ValueTemplate::Xml);
            }
            list_string(c, list, template, &mut 16_384)
        }
        _ => object_template(c, id, template).or_else(|| {
            use geo_kernel::kernel::text::ValueTemplate;
            let template = match template {
                "xml" => ValueTemplate::Xml,
                "test" => ValueTemplate::Test,
                "algebra" => ValueTemplate::Algebra,
                _ => return None,
            };
            c.template_value_string(id, template)
        }),
    }
}

/// The value of a pen stroke, `PenStrokeBezier[x,y,code,...]`, every number
/// in five significant digits (`GeoLocusStroke.getPointString`); a break
/// prints `NaN,NaN,0`.
fn stroke_string(stroke: Option<&geo_kernel::algo::stroke::StrokeData>) -> String {
    let mut fields = Vec::new();
    for p in stroke.map_or(&[][..], |s| &s.points[..]) {
        if p.is_defined() {
            fields.push(geo_kernel::algo::stroke::reference_number(p.x));
            fields.push(geo_kernel::algo::stroke::reference_number(p.y));
            fields.push(p.segment.code().to_string());
        } else {
            fields.extend(["NaN".into(), "NaN".into(), "0".into()]);
        }
    }
    format!("PenStrokeBezier[{}]", fields.join(","))
}

/// A point in the coordinate style `ToComplex` or `ToPolar` set
/// (`GeoPoint.buildValueString`): `x + yί` with a signed coefficient, or
/// `(r; θ*°)` with the angle in degrees, as the templates GeoGebra's own
/// tests replay with print.
fn styled_point(x: f64, y: f64, mode: geo_kernel::algo::point::CoordMode) -> Option<String> {
    match mode {
        geo_kernel::algo::point::CoordMode::Complex => {
            let imaginary = '\u{03af}';
            if x != 0.0 {
                let coefficient = if y == -1.0 {
                    "- ".to_string()
                } else if y == 1.0 {
                    "+ ".to_string()
                } else if y < 0.0 {
                    format!("- {}", ggb_double(-y))
                } else {
                    format!("+ {}", ggb_double(y))
                };
                Some(format!("{} {coefficient}{imaginary}", ggb_double(x)))
            } else if y == -1.0 {
                Some(format!("-{imaginary}"))
            } else if y == 1.0 {
                Some(format!("{imaginary}"))
            } else {
                Some(format!("{}{imaginary}", ggb_double(y)))
            }
        }
        geo_kernel::algo::point::CoordMode::Polar => Some(format!(
            "({}; {}*\u{00b0})",
            ggb_double(x.hypot(y)),
            ggb_double(y.atan2(x).to_degrees())
        )),
        geo_kernel::algo::point::CoordMode::Cartesian => None,
    }
}

/// A list of numbers (or of such lists) prints `{a, b, c}` in GeoGebra;
/// any other element needs the expression printer.
fn list_string(
    c: &Construction,
    list: geo_kernel::expr::List<'_>,
    template: &str,
    remaining: &mut usize,
) -> Option<String> {
    use geo_kernel::expr::Element;
    *remaining = remaining.checked_sub(list.len())?;
    let mut parts = Vec::new();
    for (index, element) in list.iter().enumerate() {
        match element {
            Element::Value(Kind::Number, Value::Number(n)) => parts.push(ggb_double(n)),
            Element::Value(Kind::Segment, Value::Segment { x1, y1, x2, y2 }) => {
                parts.push(ggb_double(segment_length(x1, y1, x2, y2)));
            }
            Element::Value(Kind::Number, Value::Undefined) => parts.push("NaN".into()),
            // a polygon in a numeric list shows its area (`toOutputValueString`)
            Element::Value(Kind::Polygon, Value::Polygon { area }) => {
                parts.push(ggb_double(area.abs()));
            }
            Element::Value(Kind::PolyLine, Value::PolyLine { length }) => {
                parts.push(ggb_double(length));
            }
            Element::Value(Kind::Point | Kind::Vector, Value::Undefined) => {
                parts.push("(NaN, NaN)".into())
            }
            Element::Value(Kind::Boolean, Value::Undefined) => parts.push("?".into()),
            Element::Value(
                Kind::Point | Kind::Vector,
                Value::Point { x, y } | Value::Vector { x, y },
            ) => {
                let coord = |v| display_number(v, template, print_places(c, template));
                parts.push(format!("({}, {})", coord(x), coord(y)));
            }
            Element::Value(Kind::Boolean, Value::Bool(b)) => parts.push(b.to_string()),
            Element::List(inner) => parts.push(list_string(c, inner, template, remaining)?),
            Element::Value(Kind::Function, _) if template == "xml" => {
                parts.push(value_string(c, list.function_at(index)?, template)?);
            }
            Element::Value(
                Kind::FunctionNVar | Kind::Curve | Kind::Line | Kind::Conic | Kind::ImplicitCurve,
                _,
            ) if template == "xml" => {
                parts.push(value_string(c, list.object_at(index)?, template)?);
            }
            Element::Text(s) => parts.push(format!("\"{s}\"")),
            _ => return None,
        }
    }
    Some(format!("{{{}}}", parts.join(", ")))
}

/// The name of the command an input calls, for filtering and per-command
/// summaries: the first capitalised call in the input, in either argument
/// form (`Midpoint(A, B)`, GeoGebra's older `Length[f]`), or `none` when
/// the input is an expression or an assignment of one.
pub fn command_of(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_uppercase() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            // A call is followed by `(` or `[` (the old form); `E` alone in
            // `1.5E10` is not one.
            if i < bytes.len() && (bytes[i] == b'(' || bytes[i] == b'[') && i - start > 1 {
                return input[start..i].to_string();
            }
            if i == start {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    "none".to_string()
}

/// Where `=` binds: outside brackets and string literals, and not part of
/// `==`, `<=`, `>=` or `!=`. `None` when the input assigns nothing.
fn top_level_equals(input: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut quote = false;
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if quote {
            if ch == '"' {
                quote = false;
            }
        } else {
            match ch {
                '"' => quote = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                '=' => {
                    let next = chars.get(i + 1) == Some(&'=');
                    let prev = i > 0 && matches!(chars[i - 1], '<' | '>' | '!' | '=');
                    if depth == 0 && !next && !prev {
                        return input.char_indices().nth(i).map(|(offset, _)| offset);
                    }
                    if next {
                        i += 1;
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

/// GeoGebra's parser accepts command calls with square brackets (`Length[f]`
/// is `Length(f)`) and the old `label:` form of an assignment, and ignores
/// spaces after commas. The kernel's script syntax has neither, so the
/// runner rewrites all three into the current forms before executing: a `[`
/// that directly follows a name starting with a capital letter (a command;
/// lists keep their indexing brackets) becomes `(` with its matching `]` as
/// `)`, a top-level `:` before the first bracket becomes `=`, and a space
/// after a comma is dropped (outside string literals).
fn normalize_syntax(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut rewritten: Vec<bool> = vec![false; chars.len()];
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    for (i, &ch) in chars.iter().enumerate() {
        if ch != '[' {
            continue;
        }
        // A command call bracket follows a name that starts with a capital.
        let mut start = i;
        while start > 0 && is_name(chars[start - 1]) {
            start -= 1;
        }
        // A command's name carries an upper-case letter (`Vertex`,
        // `nCr`); a lower-case name before `[` is an old-style list index
        // (`l[2]`), which the parentheses form reads the same way.
        if start == i || !chars[start..i].iter().any(|c| c.is_ascii_uppercase()) {
            continue;
        }
        // Find the matching `]`, counting brackets only: parentheses are
        // already balanced inside.
        let mut depth = 0usize;
        let mut close = None;
        for (j, &cj) in chars.iter().enumerate().skip(i) {
            if cj == '[' {
                depth += 1;
            } else if cj == ']' {
                depth -= 1;
                if depth == 0 {
                    close = Some(j);
                    break;
                }
            }
        }
        if let Some(close) = close {
            rewritten[i] = true;
            rewritten[close] = true;
        }
    }
    let mut quote = false;
    let mut skip_space = false;
    for (i, &ch) in chars.iter().enumerate() {
        if quote {
            out.push(ch);
            quote = ch != '"';
            continue;
        }
        if skip_space && ch.is_whitespace() {
            continue;
        }
        skip_space = false;
        match ch {
            '"' => {
                quote = true;
                out.push(ch);
            }
            '[' | ']' if rewritten[i] => out.push(if ch == '[' { '(' } else { ')' }),
            ',' => {
                out.push(ch);
                skip_space = true;
            }
            ':' => {
                // `label:input` is `label = input`: everything before the
                // colon is the label (names and spaces, no brackets yet).
                let label = !out.is_empty()
                    && out.chars().any(is_name)
                    && out.chars().all(|c| is_name(c) || c.is_whitespace());
                // An equation keeps its colon (`l: y = 2x`): the kernel
                // reads `l = y = 2x` as an assignment of `y = 2x`.
                let rest: String = chars[i + 1..].iter().collect();
                let equation = label && is_equation(&rest);
                if !label || equation {
                    out.push(ch);
                } else if chars.get(i + 1) != Some(&'=') {
                    out.push('=');
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// Whether `text` is an equation: an `=` outside brackets and strings that
/// is not part of `==`, `!=`, `<=`, `>=` or `:=`.
fn is_equation(text: &str) -> bool {
    let chars: Vec<(usize, char)> = geo_kernel::script::unquoted(text).collect();
    let mut depth = 0usize;
    chars.iter().enumerate().any(|(k, &(_, ch))| {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let before = k.checked_sub(1).map(|j| chars[j].1);
        let after = chars.get(k + 1).map(|&(_, c)| c);
        ch == '='
            && depth == 0
            && !matches!(before, Some('=' | '!' | '<' | '>' | ':'))
            && after != Some('=')
    })
}

/// The label prefix the runner gives results GeoGebra left unnamed, so an
/// input that assigns nothing can still run. No GeoGebra label looks like
/// this, and the step's line number keeps two probe steps of one method
/// apart.
const PROBE: &str = "tpairs_probe";

/// How the runner ran one pair's input.
#[derive(Debug)]
pub enum Exec {
    /// The input as written (it assigns) or rewritten with the labels
    /// GeoGebra gave its outputs.
    Script(Result<Option<Id>, String>),
    /// GeoGebra's replay named no result of this step (or the step has no
    /// result at all), so the input ran under probe labels: the recorded
    /// unlabelled outputs are compared against them by value. `probes`
    /// maps output indexes to their probe labels; an unlabelled output of
    /// a `Script` run has no probe and cannot be compared.
    Probed {
        result: Result<Option<Id>, String>,
        probes: Vec<(usize, String)>,
    },
    /// The runner cannot express the input at all: a statement about the
    /// runner, never about the kernel.
    Refused(&'static str),
    /// A scripting command run as written. Its results are its own
    /// arguments: a labelled one is compared under its label, one written
    /// in the argument goes away with the command and has nothing to show.
    AppCommand(Result<Option<Id>, String>),
}

impl Exec {
    /// The kernel's refusal, when the run produced one.
    fn error(&self) -> Option<&str> {
        match self {
            Exec::Script(Err(e))
            | Exec::AppCommand(Err(e))
            | Exec::Probed { result: Err(e), .. } => Some(e),
            _ => None,
        }
    }

    /// Whether the run created an object.
    fn created(&self) -> bool {
        matches!(
            self,
            Exec::Script(Ok(Some(_)))
                | Exec::Probed {
                    result: Ok(Some(_)),
                    ..
                }
        )
    }

    /// The probe label recorded for output `i`, if any.
    fn probe_label(&self, i: usize) -> Option<&str> {
        match self {
            Exec::Probed { probes, .. } => probes
                .iter()
                .find(|(j, _)| *j == i)
                .map(|(_, l)| l.as_str()),
            _ => None,
        }
    }
}

/// What a method runs on. GeoGebra's helper hands every input to the
/// algebra processor of a whole application, which also runs the scripting
/// commands (`SetValue`, `ZoomIn`, `Delete`, ...). A method with such a step
/// runs on a [`Workbench`], the application's document; every other method
/// runs on a bare construction, as the kernel alone.
pub enum Doc {
    Bare(Box<Construction>),
    App(Box<Workbench>),
    /// A bare construction whose inputs run with
    /// `EvalInfo.withSymbolic(true)` (`TPairs.Profile.SYMBOLIC`).
    Symbolic(Box<Construction>),
}

impl Doc {
    /// The document a method needs: the application's when one of its
    /// steps is an application command.
    pub fn for_method(method: &Method) -> Doc {
        if method
            .steps
            .iter()
            .any(|pair| is_app_line(&normalize_syntax(&pair.input)))
        {
            let mut w = Workbench::default();
            // The upstream tests run with scripting allowed.
            w.set_scripts_allowed(true);
            w.set_random_seed(RANDOM_SEED);
            // The icon `ToolImage` places: the window draws it, the test
            // only needs one.
            w.tool_pictures = Some(|_| geo_kernel::kernel::image::encode_png(1, 1, &[1, 2, 3]));
            // GeoInputBoxLinkedGeoTest.setupInput uses add() in a helper
            // outside the recorded method body. Restore its two real inputs
            // before running the unmodified SetValue step. The recording
            // stays context-incomplete and has no comparable output.
            if method.file == "geos/GeoInputBoxLinkedGeoTest.java"
                && matches!(
                    method.test.as_deref(),
                    Some(
                        "shouldBeEmptyAfterSettingComplexUndefined"
                            | "symbolicShouldBeEmptyAfterSettingComplexUndefined"
                    )
                )
            {
                w.run_line("z1:3 + i").expect("linked complex number");
                w.run_line("ib=InputBox(z1)").expect("linked input box");
            }
            Doc::App(Box::new(w))
        } else {
            let mut c = Construction::new();
            c.set_random_seed(RANDOM_SEED);
            if let Some(places) = profile_print_decimals(&method.file) {
                c.set_number_rounding(geo_kernel::kernel::control::NumberRounding::Decimals(
                    places,
                ));
            }
            if profile_symbolic(&method.file) {
                Doc::Symbolic(Box::new(c))
            } else {
                Doc::Bare(Box::new(c))
            }
        }
    }

    pub fn construction(&self) -> &Construction {
        match self {
            Doc::Bare(c) | Doc::Symbolic(c) => c,
            Doc::App(w) => w.construction(),
        }
    }

    /// Runs one line. On the application's document a line goes through the
    /// input bar (`Workbench::run_line`); the object it names is its result.
    fn exec(&mut self, line: &str) -> Result<Option<Id>, String> {
        match self {
            Doc::Bare(c) => script::exec(c, line),
            Doc::Symbolic(c) => script::exec_symbolic(c, line).map(|(id, _)| id),
            Doc::App(w) => {
                // A scripting command gives GeoGebra's helper no result,
                // also when it makes a labelled object (`ToolImage`).
                let app_command = is_app_line(line);
                let result = w.run_line(line);
                // The canvas publishes updated view bounds between input
                // submissions. AxisStep and Corner read those bounds.
                if let Some(camera) = w.take_restored_view() {
                    let (width, height) = w.view_size();
                    let view = camera.transform(width, height);
                    match w.active_view() {
                        ViewId::First => w.set_view(view),
                        ViewId::Second => w.publish_views(Some(view)),
                    }
                }
                result?;
                if app_command {
                    if let Some(camera) = w.take_restored_view() {
                        let (width, height) = w.view_size();
                        w.set_view(camera.transform(width, height));
                    }
                    return Ok(None);
                }
                let c = w.construction();
                let named = top_level_equals(line).map(|at| line[..at].trim());
                let first = named.map(|lhs| {
                    lhs.trim_start_matches('{')
                        .split(',')
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_owned()
                });
                Ok(first.and_then(|label| c.id(&label)))
            }
        }
    }
}

/// GeoGebra runs an unlabelled `SlowPlot` as a script action. The workbench
/// creates the same objects through its construction command.
fn is_app_line(line: &str) -> bool {
    Workbench::is_app_line(line)
        || line
            .trim_start()
            .strip_prefix("SlowPlot")
            .is_some_and(|tail| tail.trim_start().starts_with('('))
}

/// Runs one input the way the upstream helper does. GeoGebra's helper
/// evaluates the input and labels the results itself, so an input without
/// an assignment is rewritten with the labels GeoGebra gave its outputs;
/// results GeoGebra left unlabelled run under probe labels instead of
/// failing as a runner error, and an input with no recorded result at all
/// runs under one probe label just to ask whether the kernel runs it.
fn exec_step(doc: &mut Doc, pair: &Pair) -> Exec {
    let input = normalize_syntax(&pair.input);
    if input.trim().is_empty() {
        return Exec::Refused("the input is empty");
    }
    // An equation without a label (`x^3 + y^3 = 1`) takes the label
    // GeoGebra gave it, with a colon; any other `=` assigns.
    let equals = top_level_equals(&input);
    // A coordinate on the left of a plane equation is a variable,
    // even when its spelling alone would be a valid assignment label.
    let coordinate_equation = equals.is_some_and(|at| {
        matches!(input[..at].trim(), "x" | "y") && !is_equation(&input[at + 1..])
    });
    let unlabelled_equation = is_equation(&input)
        && (coordinate_equation || script::assignment_label(&input).is_none())
        && !input.trim_start().starts_with('{');
    if equals.is_some() && !unlabelled_equation {
        return Exec::Script(doc.exec(&input));
    }
    // An application command runs as written: its results are the objects
    // it was given (`return arg`), which keep their labels, and the input
    // bar drops the ones written in the argument.
    if matches!(doc, Doc::App(_)) && is_app_line(&input) {
        return Exec::AppCommand(doc.exec(&input));
    }
    // CommandsTest.java:4052 and :4056 submit bare point labels to the
    // algebra processor and compare the returned objects.
    let c = doc.construction();
    let bare_label = c.id(input.trim()).is_some_and(
        |id| matches!(pair.outputs.as_slice(), [out] if out.label.as_deref() == Some(c.label(id))),
    );
    if bare_label {
        return Exec::Script(doc.exec(&input));
    }
    let line = pair.id.rsplit(':').next().unwrap_or("0");
    if pair.outputs.is_empty() {
        return Exec::Probed {
            result: doc.exec(&format!(
                "{PROBE}_{line} {} {input}",
                if unlabelled_equation { ':' } else { '=' }
            )),
            probes: Vec::new(),
        };
    }
    let mut labels: Vec<String> = Vec::with_capacity(pair.outputs.len());
    let mut probes = Vec::new();
    for (i, out) in pair.outputs.iter().enumerate() {
        match out.label.as_deref() {
            Some(label) => labels.push(label.to_string()),
            _ => {
                let probe = format!("{PROBE}_{line}_{i}");
                probes.push((i, probe.clone()));
                labels.push(probe);
            }
        }
    }
    // A polygon clip can index even one explicitly named segment. Carry
    // the labels returned by the unassigned call as explicit slots.
    let segment_slots = matches!(
        command_of(&input).as_str(),
        "IntersectPath" | "IntersectionPaths" | "IntersectRegion"
    ) && pair.outputs.iter().all(|out| out.class == "GeoSegment");
    let rewritten = if labels.len() == 1 && !segment_slots {
        let sign = if unlabelled_equation { ':' } else { '=' };
        format!("{} {sign} {}", labels[0], input)
    } else {
        format!("{{{}}} = {}", labels.join(", "), input)
    };
    let result = doc.exec(&rewritten);
    if probes.is_empty() {
        Exec::Script(result)
    } else {
        Exec::Probed { result, probes }
    }
}

/// Why a step cannot pass yet. The categories of `t-pairs-gaps.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    /// A command the kernel does not know.
    #[serde(rename = "unsupported-command")]
    UnsupportedCommand,
    /// A known command in a form the kernel refuses or cannot compute.
    #[serde(rename = "unsupported-form")]
    UnsupportedForm,
    /// Needs GeoGebra's CAS.
    #[serde(rename = "cas")]
    Cas,
    /// A command that changes the app or the view (SetValue, ZoomIn, ...),
    /// not the construction.
    #[serde(rename = "app-command")]
    AppCommand,
    /// The values agree but GeoGebra's string needs formatting this crate
    /// has no GeoGebra-compatible counterpart for yet.
    #[serde(rename = "text-formatting")]
    TextFormatting,
    /// The step leaves the plane z = 0 or uses a 3D-only class.
    #[serde(rename = "3d")]
    ThreeD,
    /// The kernel computes something else than GeoGebra for a supported
    /// command: a bug to fix, the reason the lane exists.
    #[serde(rename = "kernel-mismatch")]
    KernelMismatch,
    /// The recorded GeoGebra value comes from the harness without a CAS
    /// backend (its dummy CAS answers nothing), while the upstream test
    /// expects a mocked CAS value; the kernel's own answer is the real one.
    #[serde(rename = "dummy-cas-expectation")]
    DummyCasExpectation,
    /// The method does something between the steps that the replay cannot
    /// (a move, a settings change, Java-side state), so later steps may
    /// legitimately differ.
    #[serde(rename = "incomplete-context")]
    IncompleteContext,
    /// The step assigns to a label that exists: a redefine, which the
    /// kernel's `add` refuses.
    #[serde(rename = "redefine")]
    Redefine,
    /// A GeoGebra class the golden schema has no type for (text, locus,
    /// implicit curve, ...).
    #[serde(rename = "unsupported-type")]
    UnsupportedType,
    /// GeoGebra refuses the input and the kernel accepts it, or the other
    /// way round in a way the categories above do not explain.
    #[serde(rename = "error-behaviour")]
    ErrorBehaviour,
    /// An output GeoGebra left without a label.
    #[serde(rename = "unlabelled")]
    Unlabelled,
    /// The step fails only because an earlier step of its method already
    /// failed here and the object this input names was never created. The
    /// entry points at that root step; fixing it is the lane's work, not
    /// this input's.
    #[serde(rename = "cascade")]
    Cascade,
    /// The runner itself cannot express the input (nothing recorded names a
    /// result it could run it under). A statement about the runner, not
    /// about the kernel.
    #[serde(rename = "runner-limit")]
    RunnerLimit,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::UnsupportedCommand => "unsupported-command",
            Category::UnsupportedForm => "unsupported-form",
            Category::Cas => "cas",
            Category::AppCommand => "app-command",
            Category::TextFormatting => "text-formatting",
            Category::ThreeD => "3d",
            Category::KernelMismatch => "kernel-mismatch",
            Category::DummyCasExpectation => "dummy-cas-expectation",
            Category::IncompleteContext => "incomplete-context",
            Category::Redefine => "redefine",
            Category::UnsupportedType => "unsupported-type",
            Category::ErrorBehaviour => "error-behaviour",
            Category::Unlabelled => "unlabelled",
            Category::Cascade => "cascade",
            Category::RunnerLimit => "runner-limit",
        }
    }
}

/// One output (or the step itself) that does not agree, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Disagreement {
    /// Output label, or `step` for the whole input.
    pub label: String,
    pub why: String,
}

/// How a passing step passed. The passes of a run are reported by kind:
/// only [`PassKind::ComparedValue`] says the kernel computed what GeoGebra
/// computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassKind {
    /// The outputs were compared by value through the golden rules and the
    /// step exercised the kernel beyond reading a literal.
    ComparedValue,
    /// The reference captured a locus definition without its samples.
    ComparedDefinition,
    /// A literal assignment (`A = (1, 2)`, `r = 5`, `t = {1, 2}`): agreeing
    /// says the parser read the literal, nothing more.
    ParseOnly,
    /// GeoGebra's replay and the kernel agree the input creates no output;
    /// that zero is exactly what the upstream helper asserted.
    NoOutput,
    /// GeoGebra refuses the input and so does the kernel: agreement about
    /// the error class (GeoGebra's own class is recorded with the pair;
    /// the kernel has no classes, so the refusal itself is what matches).
    ErrorClass,
    /// The step agrees, but its method's replay context is incomplete, so
    /// the agreement may be coincidence.
    ContextIncomplete,
}

impl PassKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PassKind::ComparedValue => "compared-value",
            PassKind::ComparedDefinition => "compared-definition",
            PassKind::ParseOnly => "parse-only",
            PassKind::NoOutput => "no-output",
            PassKind::ErrorClass => "error-class",
            PassKind::ContextIncomplete => "context-incomplete",
        }
    }
}

/// What running one pair produced.
#[derive(Debug, Clone)]
pub struct StepOutcome {
    pub id: String,
    pub command: String,
    pub disagreements: Vec<Disagreement>,
    /// The category the failures suggest, `None` when the step passes.
    pub category: Option<Category>,
    /// How the step passed, `None` when it is a gap.
    pub pass: Option<PassKind>,
}

impl StepOutcome {
    /// A display mismatch leaves the computed objects available to later steps.
    pub fn blocks_later_steps(&self) -> bool {
        self.disagreements.iter().any(|d| !text_disagreement(d))
    }
}

fn text_disagreement(disagreement: &Disagreement) -> bool {
    disagreement.why.starts_with("string `") || disagreement.why.contains("no GeoGebra-style text")
}

/// Compares one output of a step against its recorded object and string,
/// by the label GeoGebra gave it.
fn compare_output(
    c: &Construction,
    out: &Output,
    values_only: bool,
    pair: &Pair,
) -> Vec<Disagreement> {
    let mut bad = Vec::new();
    let Some(label) = out.label.as_deref() else {
        bad.push(Disagreement {
            label: "step".into(),
            why: format!("GeoGebra left the output unlabelled (`{}`)", out.class),
        });
        return bad;
    };
    let Some(id) = c.id(label) else {
        bad.push(Disagreement {
            label: label.into(),
            why: format!(
                "GeoGebra creates a `{}` here, the kernel has no object with this label",
                out.class
            ),
        });
        return bad;
    };
    compare_at(c, out, label, id, values_only, pair)
}

/// [`compare_output`], against a result the runner ran under a probe label.
fn compare_probed(
    c: &Construction,
    out: &Output,
    probe: &str,
    values_only: bool,
    pair: &Pair,
) -> Vec<Disagreement> {
    match c.id(probe) {
        Some(id) => compare_at(c, out, probe, id, values_only, pair),
        None => vec![Disagreement {
            label: probe.into(),
            why: format!(
                "the kernel names no result for the unlabelled `{}` (probe `{probe}` \
                 created no object)",
                out.class
            ),
        }],
    }
}

/// A legacy multivariate recording uses `null` for every nonfinite sample.
fn compare_legacy_nvar(c: &Construction, id: Id, expected: &Expected) -> Result<(), String> {
    let Some(crate::model::ExpectedData::FunctionNVar(samples)) = &expected.data else {
        return compare_extra(c, id, expected).map(|_| ());
    };
    if expected.kind != Kind::FunctionNVar || !c.value(id).is_defined() {
        return compare_extra(c, id, expected).map(|_| ());
    }
    crate::compare::compare_nvar_samples(samples, |x, y| c.function_value_xy(id, x, y)).map(|_| ())
}

fn legacy_implicit(c: &Construction, id: Id, equation: &str) -> Option<Result<(), String>> {
    if c.equation_form(id) != Some(&geo_kernel::kernel::EquationForm::Implicit) {
        return None;
    }
    let actual = c.implicit_coefficients(id)?;
    let (lhs, rhs) = equation.split_once('=')?;
    let expected =
        script::load(&format!("f(x,y) = ({lhs}) - ({rhs})\nc = ImplicitCurve(f)")).ok()?;
    let expected = expected.implicit_coefficients(expected.id("c")?)?;
    Some(
        if crate::compare::implicit_matrices_agree(expected, actual) {
            Ok(())
        } else {
            Err(format!(
                "implicit coefficients {actual:?} do not match {expected:?}"
            ))
        },
    )
}

// The original Session.fields writes defined=false when getCoeff() is null.
// For these equations GeoImplicitCurve.isDefined() was true. Supplement the
// exact XML check with evaluateImplicitCurve values from the pinned Linux runtime at
// (2,1), (3,-2), (-2,1), (0,0). Never infer definedness from the string alone.
fn implicit_samples(pair: &Pair, out: &Output) -> Option<[f64; 4]> {
    if pair.template != "xml" {
        return None;
    }
    let raw = out.object.as_ref()?;
    let missing = serde_json::json!({"type":"implicit","defined":false});
    if pair.id == "arithmetic/ArithmeticTest.java:267"
        && out.class == "GeoList"
        && raw["elements"][0] == missing
    {
        return Some([
            0.09070257317431829,
            0.8588799919401328,
            1.9092974268256817,
            1.,
        ]);
    }
    if out.class != "GeoImplicitCurve" || *raw != missing {
        return None;
    }
    match pair.id.as_str() {
        "arithmetic/ArithmeticTest.java:682" => Some([36.63473536961897, 4., f64::NAN, 3.]),
        "commands/CommandsTest.java:506" => Some([
            0.09070257317431829,
            3.8588799919401326,
            1.9092974268256817,
            0.,
        ]),
        "commands/RedefineTest.java:330" | "commands/RedefineTest.java:332" => {
            Some([1., 3.4444444444444446, 1., f64::INFINITY])
        }
        _ => None,
    }
}

/// Compares the recorded output against the kernel's object `id`, printed
/// as `label` in messages.
fn compare_at(
    c: &Construction,
    out: &Output,
    label: &str,
    id: Id,
    values_only: bool,
    pair: &Pair,
) -> Vec<Disagreement> {
    let mut bad = Vec::new();
    let Some(raw) = out.object.as_ref() else {
        // Older pairs recorded generated implicit polynomials as equation
        // strings. Recover their numeric coefficients for the same comparison
        // used by the structured snapshots.
        if out.class == "GeoImplicitCurve" {
            if let Some(result) = legacy_implicit(c, id, &out.string) {
                if let Err(why) = result {
                    bad.push(Disagreement {
                        label: label.into(),
                        why,
                    });
                }
                return bad;
            }
        }
        if out.class == "GeoLocus" && c.kind(id) == Kind::Locus {
            if let Some(text) = value_string(c, id, &pair.template) {
                if text != out.string {
                    bad.push(Disagreement {
                        label: label.into(),
                        why: format!("definition `{text}` does not match `{}`", out.string),
                    });
                }
                return bad;
            }
        }
        // The schema has no type for this class; only a 3D object that left
        // the plane (or a 3D-only class) keeps `object` empty, every other
        // class is simply not supported by the schema.
        let category_note = if out.class.ends_with("3D") || out.class == "GeoPolyhedron" {
            "3d"
        } else {
            "unsupported-type"
        };
        bad.push(Disagreement {
            label: label.into(),
            why: format!(
                "class `{}` has no schema object ({category_note}); string `{}`",
                out.class, out.string
            ),
        });
        return bad;
    };
    let schema = out.schema.unwrap_or(2);
    let expected: Expected = crate::model::expected_from_json_in(raw, schema)
        .unwrap_or_else(|e| panic!("verified pair output of `{label}` does not parse: {e}"));
    // The value, through the golden comparison rules.
    let actual = c.value(id);
    let kind = c.kind(id);
    if let Some(samples) = implicit_samples(pair, out) {
        let text = value_string(c, id, &pair.template);
        // A list equation has one residual and a line. Check the line
        // independently against its original numeric snapshot too.
        let curve = if out.class == "GeoList" {
            let checked = (|| {
                let list = c.elements(id)?;
                let crate::model::ExpectedData::List(items) = expected.data.as_ref()? else {
                    return None;
                };
                if list.len() != 2 || items.len() != 2 || kind != Kind::List {
                    return None;
                }
                let geo_kernel::expr::Element::Value(k, v) = list.get(1)? else {
                    return None;
                };
                crate::compare::compare(&items[1], k, &v).ok()?;
                list.object_at(0)
            })();
            let Some(curve) = checked else {
                bad.push(Disagreement {
                    label: label.into(),
                    why: "equation list or companion line differs".into(),
                });
                return bad;
            };
            curve
        } else {
            id
        };
        if c.kind(curve) != Kind::ImplicitCurve
            || !c.value(curve).is_defined()
            || !c.is_expression_implicit(curve)
            || c.implicit_coefficients(curve).is_some()
            || text.as_ref() != Some(&out.string)
        {
            bad.push(Disagreement {
                label: label.into(),
                why: format!(
                    "expected a defined coefficient-free curve `{}`, got {actual:?} {text:?}",
                    out.string
                ),
            });
            return bad;
        }
        for ((x, y), want) in [(2., 1.), (3., -2.), (-2., 1.), (0., 0.)]
            .into_iter()
            .zip(samples)
        {
            let got = c.implicit_value(curve, x, y);
            if !got.is_some_and(|v| {
                v == want || (v.is_nan() && want.is_nan()) || (v - want).abs() <= 1e-9
            }) {
                bad.push(Disagreement {
                    label: label.into(),
                    why: format!("implicit residual at ({x}, {y}) was {got:?}, expected {want}"),
                });
            }
        }
        return bad;
    }
    // The point snapshot loses nonfinite coordinates. Its string still
    // records both coordinates, including the direction of infinity.
    if expected.kind == Kind::Point
        && expected.data.is_none()
        && out.string.starts_with('(')
        && out.string.contains("Infinity")
        && kind == Kind::Point
        && value_string(c, id, &pair.template).as_deref() == Some(out.string.as_str())
    {
        return bad;
    }
    // ±Infinity is recorded as an undefined number (the schema has no
    // infinity), which drops the sign; the string keeps it. It is a value,
    // not an undefined one: the kernel must hold the very same infinity.
    if let Some(inf) = recorded_infinity(out, &expected) {
        if !matches!(actual, Value::Number(n) if n == inf) {
            bad.push(Disagreement {
                label: label.into(),
                why: format!(
                    "{actual:?} does not match `{}` (GeoGebra records the value {}, \
                     not an undefined number)",
                    out.string, inf
                ),
            });
            return bad;
        }
    } else {
        let value_error = if matches!(kind, Kind::Arc | Kind::Sector) {
            compare_arc(&expected, kind, &actual, c.arc(id).as_ref()).err()
        } else if kind == Kind::Conic {
            compare_conic(&expected, kind, &actual, c.conic(id).as_ref())
                .0
                .err()
        } else if kind == Kind::PenStroke {
            crate::compare::compare_stroke(&expected, kind, &actual, c.stroke(id)).err()
        } else if kind == Kind::Locus {
            compare_locus(&expected, kind, &actual, c.locus(id)).err()
        } else if kind == Kind::List {
            compare_list(c, &expected, kind, c.elements(id)).err()
        } else if kind == Kind::FunctionNVar {
            if schema < 4 {
                compare_legacy_nvar(c, id, &expected).err()
            } else {
                compare_extra(c, id, &expected).err()
            }
        } else if kind == Kind::PieChart && expected.kind == kind {
            crate::compare::compare_pie(&expected, c.chart(id).and_then(|data| data.pie.as_ref()))
                .err()
        } else if matches!(
            kind,
            Kind::Text | Kind::InputBox | Kind::Curve | Kind::ImplicitCurve
        ) {
            compare_extra(c, id, &expected).err()
        } else {
            let vertices: Vec<_> = c.vertices(id).collect();
            // Schema 2 writes every nonfinite sample as `null`, so an
            // infinity there is indistinguishable from NaN.
            let sample = |x| {
                c.function_value(id, x).map(|v| {
                    if schema < 4 && v.is_infinite() {
                        f64::NAN
                    } else {
                        v
                    }
                })
            };
            compare_sampled(&expected, kind, &actual, &vertices, Some(&sample)).err()
        };
        if let Some(why) = value_error {
            bad.push(Disagreement {
                label: label.into(),
                why: format!("{actual:?} does not match `{}` ({why})", out.string),
            });
            return bad;
        }
    }
    if values_only {
        return bad;
    }
    // The string, where a GeoGebra-compatible formatter exists.
    let shown = value_string(c, id, &pair.template);
    match shown {
        Some(text) if text != out.string => bad.push(Disagreement {
            label: label.into(),
            why: format!("string `{text}`, GeoGebra prints `{}`", out.string),
        }),
        Some(_) => {}
        None => bad.push(Disagreement {
            label: label.into(),
            why: format!(
                "values agree but `{}` of kind {kind} has no GeoGebra-style text yet; \
                 GeoGebra prints `{}`",
                out.class, out.string
            ),
        }),
    }
    bad
}

/// The signed infinity a recorded output holds, when it holds one: the
/// schema writes ±Infinity as an undefined number, so the sign is read
/// back from GeoGebra's string.
fn recorded_infinity(out: &Output, expected: &Expected) -> Option<f64> {
    if expected.kind != Kind::Number || expected.data.is_some() {
        return None;
    }
    match out.string.trim() {
        "Infinity" | "\u{221e}" => Some(f64::INFINITY),
        "-Infinity" | "-\u{221e}" => Some(f64::NEG_INFINITY),
        _ => None,
    }
}

/// Whether the input assigns a literal (`A = (1, 2)`, `r = 5`, `t = {1, 2}`):
/// numbers, points and vectors of numbers, booleans, and lists of these,
/// nothing symbolic. Such a step can only exercise the parser.
fn assigns_literal(input: &str) -> bool {
    let input = normalize_syntax(input);
    // a labelled equation keeps its colon (`a: x = 6`) and assigns nothing
    top_level_equals(&input)
        .is_some_and(|eq| !input[..eq].contains(':') && is_literal(&input[eq + 1..]))
}

/// The literal grammar of [`assigns_literal`].
fn is_literal(s: &str) -> bool {
    let s = s.trim();
    if matches!(s, "true" | "false") {
        return true;
    }
    let (open, close) = match s.as_bytes().first() {
        Some(b'(') => (b'(', b')'),
        Some(b'{') => (b'{', b'}'),
        _ => return s.parse::<f64>().is_ok(),
    };
    let Some(body) = s
        .strip_prefix(open as char)
        .and_then(|t| t.strip_suffix(close as char))
    else {
        return false;
    };
    let mut depth = 0i32;
    let mut part = String::new();
    for ch in body.chars() {
        match ch {
            '(' | '{' => {
                depth += 1;
                part.push(ch);
            }
            ')' | '}' => {
                depth -= 1;
                part.push(ch);
            }
            ',' | ';' if depth == 0 => {
                if !is_literal(&part) {
                    return false;
                }
                part.clear();
            }
            c => part.push(c),
        }
    }
    // `{}` is the empty list GeoGebra also treats as a literal.
    part.is_empty() || is_literal(&part)
}

/// The bucket a passing step with compared outputs belongs to.
fn pass_kind(pair: &Pair) -> PassKind {
    if !pair.context_complete {
        PassKind::ContextIncomplete
    } else if assigns_literal(&pair.input) {
        PassKind::ParseOnly
    } else if pair
        .outputs
        .iter()
        .any(|out| out.class == "GeoLocus" && out.object.is_none())
    {
        PassKind::ComparedDefinition
    } else {
        PassKind::ComparedValue
    }
}

/// Commands whose answers come from GeoGebra's CAS.
const CAS_COMMANDS: &[&str] = &[
    "CSolve",
    "CSolutions",
    "NSolve",
    "NSolutions",
    "Solve",
    "Solutions",
    "Limit",
    "LimitAbove",
    "LimitBelow",
    "PartialFractions",
    "TrigExpand",
    "TrigCombine",
    "TrigSimplify",
    "Factor",
    "Expand",
    "Simplify",
    "NSolveODE",
    "NDerivative",
    "NumericIntegral",
    "NIntegral",
    "CompleteSquare",
    "Laplace",
    "SolveODE",
    "FurtherCommand",
];

/// Commands that change the app, the view or an object's settings instead
/// of the construction.
const APP_COMMANDS: &[&str] = &[
    "SetValue",
    "SetCoords",
    "SetImage",
    "SetLevelOfDetail",
    "SetCaption",
    "SetColor",
    "SetDynamicColor",
    "SetBackgroundColor",
    "SetLineThickness",
    "SetPointSize",
    "SetPointStyle",
    "SetLineStyle",
    "SetFixed",
    "SetVisibleInView",
    "SetLabelMode",
    "ShowLabel",
    "ShowTrace",
    "SetConditionToShowObject",
    "SetConstructionStep",
    "UpdateConstruction",
    "SetPerspective",
    "SetActiveView",
    "CenterView",
    "ZoomIn",
    "ZoomOut",
    "Pan",
    "SetSeed",
    "Rename",
    "Delete",
    "Execute",
    "RunClickScript",
    "SetTooltipMode",
    "SetLayer",
    "SelectObjects",
    "SetViewDirection",
    "StartAnimation",
    "StopAnimation",
    "StartRecord",
    "StartLogging",
    "StopLogging",
    "SetNoise",
    "ShowAxes",
    "ShowGrid",
    "ShowLayer",
    "HideLayer",
    "ExportImage",
    "PlaySound",
    "ToolImage",
    "ReadText",
    "Repeat",
    "SlowPlot",
    "RunUpdateScript",
    "SetAxesRatio",
    "SetDecoration",
    "SetTrace",
    "SetFilling",
    "SetLineOpacity",
    "SetSpinSpeed",
    "FillCells",
    "FillColumn",
    "FillRow",
    "TurtleForward",
    "TurtleBack",
    "TurtleLeft",
    "TurtleRight",
    "TurtleUp",
    "TurtleDown",
];

fn missing_name<'a>(error: &'a str, diagnostic: &str) -> Option<&'a str> {
    error
        .split_once(diagnostic)?
        .1
        .split_once('`')
        .map(|(name, _)| name)
}

fn is_inline_operand(operand: &str) -> bool {
    !operand
        .chars()
        .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '\'' | '{' | '}' | '$'))
}

/// Picks the category from the failure and, for a missing object, its
/// recorded producer in this method.
fn classify(
    pair: &Pair,
    exec: &Exec,
    bad: &[Disagreement],
    prior_failure: Option<&str>,
    inline_3d_intersection: bool,
) -> Category {
    if let Exec::Refused(_) = exec {
        return Category::RunnerLimit;
    }
    if let Some(e) = exec.error() {
        // A nested call is a form the kernel's syntax does not have, not a
        // missing command.
        if e.contains("a command inside a command is not supported") {
            return Category::UnsupportedForm;
        }
        if inline_3d_intersection {
            return Category::UnsupportedForm;
        }
        if prior_failure.is_some() {
            return Category::Cascade;
        }
        if let Some(operand) = missing_name(e, "unknown object `") {
            return if is_inline_operand(operand) {
                Category::UnsupportedForm
            } else if !pair.context_complete {
                Category::IncompleteContext
            } else {
                Category::ErrorBehaviour
            };
        }
    }
    if !pair.context_complete {
        return Category::IncompleteContext;
    }
    if bad
        .iter()
        .any(|d| d.why.starts_with("GeoGebra left the output unlabelled"))
    {
        return Category::Unlabelled;
    }
    let command = command_of(&pair.input);
    if let Some(e) = exec.error() {
        if e.contains("already exists") {
            return Category::Redefine;
        }
        if CAS_COMMANDS.contains(&command.as_str()) {
            return Category::Cas;
        }
        if APP_COMMANDS.contains(&command.as_str()) {
            return Category::AppCommand;
        }
        // The old input syntax (`Length[...]`, `g:...`) and expressions the
        // kernel cannot parse are forms, not missing commands.
        if command == "none" || e.contains("unexpected `[`") || e.contains("unexpected `:`") {
            return Category::UnsupportedForm;
        }
        return Category::UnsupportedCommand;
    }
    if pair.error.is_some() {
        return Category::ErrorBehaviour;
    }
    if bad.iter().any(|d| d.why.contains("(3d)")) {
        return Category::ThreeD;
    }
    if bad.iter().any(|d| d.why.contains("(unsupported-type)")) {
        return Category::UnsupportedType;
    }
    // The harness records the upstream classes without a CAS: with the
    // Giac backend a CAS command answers where that recording has `?`.
    let no_cas_recording = geo_kernel::giac_backend_active()
        && CAS_COMMANDS.contains(&command.as_str())
        && !bad.is_empty()
        && bad
            .iter()
            .all(|d| d.why.contains("expected undefined, kernel has a value"));
    let mocked_cas = no_cas_recording
        || pair
            .note
            .as_deref()
            .is_some_and(|note| note.contains("mocked CAS"));
    if bad
        .iter()
        .any(|d| d.why.contains("the kernel has no object with this label"))
    {
        return Category::KernelMismatch;
    }
    if bad.iter().any(|d| d.why.contains("does not match")) {
        return if mocked_cas {
            Category::DummyCasExpectation
        } else {
            Category::KernelMismatch
        };
    }
    if bad.iter().any(text_disagreement) {
        return Category::TextFormatting;
    }
    Category::KernelMismatch
}

/// Replays a method and attributes missing objects to the failed steps
/// that were supposed to create their labels.
/// The seed `TPairs.createApp` gives every app: the upstream classes leave
/// it unset or set 42.
const RANDOM_SEED: i32 = 42;

pub fn replay_method(method: &Method) -> impl Iterator<Item = StepOutcome> + '_ {
    let mut doc = Doc::for_method(method);
    let mut missing = BTreeMap::new();
    method.steps.iter().map(move |pair| {
        let out = run_pair(&mut doc, pair, Some(&missing));
        let c = doc.construction();
        if out.blocks_later_steps() {
            for recorded in &pair.outputs {
                if let Some(label) = recorded.label.as_deref() {
                    if pair.input.trim() != label && c.id(label).is_none() {
                        missing.insert(
                            canonical_label(label),
                            (pair.id.as_str(), recorded.class.as_str()),
                        );
                    }
                }
            }
        }
        out
    })
}

fn canonical_label(label: &str) -> String {
    if let Some((base, suffix)) = label.rsplit_once('_') {
        if !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) {
            return format!("{base}_{{{suffix}}}");
        }
    }
    label.to_owned()
}

/// Runs one pair on the construction and compares everything recorded.
fn run_pair(
    doc: &mut Doc,
    pair: &Pair,
    missing: Option<&BTreeMap<String, (&str, &str)>>,
) -> StepOutcome {
    let exec = exec_step(doc, pair);
    let c = doc.construction();
    let error = exec.error();
    // The application's input bar names a missing object as an undefined
    // variable.
    let operand = error.and_then(|error| {
        missing_name(error, "unknown object `")
            .or_else(|| missing_name(error, "undefined variable `"))
    });
    let prior_failure = (|| {
        let missing = missing?;
        if let Some(label) = operand {
            return missing.get(&canonical_label(label)).map(|&(id, _)| id);
        }
        // Without its definition, the parser treats a named function call
        // as a command. Require a recorded function producer for that name.
        let name = missing_name(error?, "unknown command `")?;
        let &(id, class) = missing.get(&canonical_label(name))?;
        matches!(class, "GeoFunction" | "GeoFunctionNVar").then_some(id)
    })();
    let command = command_of(&pair.input);
    let inline_3d_intersection = command == "IntersectPath"
        && operand.is_some_and(|name| name == "z" || name.contains('='))
        && pair.input.contains('=')
        && pair.outputs.iter().any(|out| out.class.ends_with("3D"));
    // The polynomial CAS is checked through structured outputs. Its
    // presentation conventions are documented independently.
    let values_only = matches!(
        command.as_str(),
        "Expand"
            | "Factor"
            | "IFactor"
            | "Simplify"
            | "CompleteSquare"
            | "IsFactored"
            | "Solve"
            | "Solutions"
            | "NSolve"
            | "NSolutions"
            | "NextPrime"
            | "PreviousPrime"
            | "CommonDenominator"
            | "Degree"
            | "Coefficients"
            | "Numerator"
            | "Denominator"
            | "Polynomial"
            | "Factors"
    );
    let mut bad = Vec::new();
    let mut pass = None;
    if let Exec::Refused(why) = &exec {
        bad.push(Disagreement {
            label: "step".into(),
            why: format!("the runner cannot run this input: {why}"),
        });
    } else {
        match exec.error() {
            Some(e) => {
                if pair.error.is_some() {
                    // Both refuse the input. GeoGebra's own refusal is recorded
                    // with the pair (its class, like IllegalStateException);
                    // the kernel has no error classes, so the refusal itself is
                    // the agreement.
                    pass = Some(PassKind::ErrorClass);
                } else if inline_3d_intersection {
                    bad.push(Disagreement {
                        label: "step".into(),
                        why: format!(
                            "the kernel has no inline 3D equation operands for IntersectPath: {e}"
                        ),
                    });
                } else if let Some(root) = prior_failure {
                    bad.push(Disagreement {
                        label: "step".into(),
                        why: format!(
                            "the kernel refuses the input: {e}; the method's step `{root}` \
                         was expected to create the missing label"
                        ),
                    });
                } else {
                    let reason = match operand {
                        Some(input)
                            if command == "Distance"
                                && input.contains('=')
                                && input
                                    .split(|ch: char| !ch.is_alphabetic())
                                    .any(|name| name == "z") =>
                        {
                            format!("the kernel has no 3D planes for Distance and treats `{input}` as an object label")
                        }
                        Some(input) if is_inline_operand(input) => {
                            format!(
                                "the kernel treats the inline operand `{input}` as an object label"
                            )
                        }
                        _ => format!("the kernel refuses the input: {e}"),
                    };
                    bad.push(Disagreement {
                        label: "step".into(),
                        why: reason,
                    });
                }
            }
            None => {
                if pair.error.is_some() {
                    bad.push(Disagreement {
                        label: "step".into(),
                        why: format!(
                            "GeoGebra refuses the input ({}), the kernel accepts it",
                            error_class(pair.error.as_deref().unwrap_or_default())
                        ),
                    });
                } else if pair.outputs.is_empty() {
                    // The upstream helper asserted exactly the number of results
                    // it expected: zero. Passing needs the kernel to create
                    // nothing too.
                    if exec.created() {
                        bad.push(Disagreement {
                            label: "step".into(),
                            why: "the kernel creates an object here, GeoGebra's replay created \
                                  none (the upstream helper asserts the input has no result)"
                                .into(),
                        });
                    } else {
                        pass = Some(PassKind::NoOutput);
                    }
                } else {
                    for (i, out) in pair.outputs.iter().enumerate() {
                        match (&out.label, exec.probe_label(i)) {
                            (_, Some(probe)) => {
                                bad.extend(compare_probed(c, out, probe, values_only, pair))
                            }
                            (Some(_), None) => {
                                bad.extend(compare_output(c, out, values_only, pair))
                            }
                            (None, None) if matches!(exec, Exec::AppCommand(_)) => {}
                            (None, None) => bad.push(Disagreement {
                                label: "step".into(),
                                why: format!(
                                    "GeoGebra left the output unlabelled (`{}`)",
                                    out.class
                                ),
                            }),
                        }
                    }
                    if bad.is_empty() {
                        pass = Some(pass_kind(pair));
                    }
                }
            }
        }
    }
    let category = if bad.is_empty() {
        None
    } else {
        Some(classify(
            pair,
            &exec,
            &bad,
            prior_failure,
            inline_3d_intersection,
        ))
    };
    StepOutcome {
        id: pair.id.clone(),
        command,
        disagreements: bad,
        category,
        pass,
    }
}

/// The class of a refusal GeoGebra recorded, for messages: the exception
/// kind of `AssertionError: java.lang.IllegalStateException: ...`, without
/// its package.
fn error_class(error: &str) -> &str {
    let named = error
        .split_once(": ")
        .and_then(|(_, rest)| rest.split_once(':'))
        .map(|(kind, _)| kind.trim());
    let class = named.unwrap_or_else(|| error.split(':').next().unwrap_or(error).trim());
    class.rsplit('.').next().unwrap_or(class)
}

/// One gap entry of `t-pairs-gaps.toml`.
#[derive(Deserialize)]
struct GapEntry {
    id: String,
    category: Category,
    reason: String,
    mismatches: Vec<String>,
    phase: Option<u8>,
    phase_step: Option<String>,
}

#[derive(Deserialize)]
struct GapFile {
    #[serde(default)]
    gap: Vec<GapEntry>,
}

fn read_gap_file(text: &str) -> Result<GapFile, String> {
    toml::from_str(text).map_err(|e| format!("t-pairs-gaps.toml: {e}"))
}

/// The loaded gap list: step id to (category, reason, mismatch labels).
pub type Gaps = BTreeMap<String, (Category, String, BTreeMap<String, ()>)>;

/// Parses `t-pairs-gaps.toml`.
pub fn parse_gaps(text: &str) -> Result<Gaps, String> {
    let file = read_gap_file(text)?;
    let mut gaps = Gaps::new();
    for g in file.gap {
        if g.reason.trim().is_empty() {
            return Err(format!("t-pairs-gaps.toml: `{}` has an empty reason", g.id));
        }
        if g.mismatches.is_empty() {
            return Err(format!("t-pairs-gaps.toml: `{}` lists no mismatches", g.id));
        }
        let labels = g.mismatches.into_iter().map(|l| (l, ())).collect();
        if gaps
            .insert(g.id.clone(), (g.category, g.reason, labels))
            .is_some()
        {
            return Err(format!("t-pairs-gaps.toml: `{}` is listed twice", g.id));
        }
    }
    Ok(gaps)
}

/// Escapes a string for a TOML basic (double-quoted) string.
fn toml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Serialises the gap list by id, preserving phase metadata for unchanged gaps.
pub fn write_gaps(gaps: &Gaps, previous: &str) -> Result<String, String> {
    let previous: BTreeMap<_, _> = read_gap_file(previous)?
        .gap
        .into_iter()
        .map(|gap| (gap.id.clone(), gap))
        .collect();
    let mut out = String::from(
        "# Verified t-pairs the kernel cannot pass yet.\n\
         #\n\
         # Every entry needs the step id (`file:line` in GeoGebra's tests), a\n\
         # category, a non-empty reason and the exact list of disagreeing\n\
         # outputs (their labels, `step` for the whole input):\n\
         #\n\
         # [[gap]]\n\
         # id = \"commands/CommandsTest.java:1234\"\n\
         # category = \"kernel-mismatch\"\n\
         # reason = \"why the kernel differs from GeoGebra\"\n\
         # mismatches = [\"A\", \"B\"]\n\
         #\n\
         # The test fails when a listed step disagrees elsewhere, or agrees\n\
         # where the list says it does not, so an entry can neither hide a\n\
         # new difference nor go stale.\n\n",
    );
    for (id, (category, reason, labels)) in gaps {
        let _ = writeln!(out, "[[gap]]\nid = \"{}\"", toml_escape(id));
        let unchanged = previous.get(id).filter(|old| {
            old.category == *category
                && old.reason == *reason
                && old.mismatches.len() == labels.len()
                && old
                    .mismatches
                    .iter()
                    .all(|label| labels.contains_key(label))
        });
        if let Some((phase, step)) =
            unchanged.and_then(|old| old.phase.zip(old.phase_step.as_deref()))
        {
            let _ = writeln!(
                out,
                "phase = {phase}\nphase_step = \"{}\"",
                toml_escape(step)
            );
        }
        let _ = writeln!(
            out,
            "category = \"{}\"\nreason = \"{}\"\nmismatches = [{}]\n",
            category.as_str(),
            toml_escape(reason),
            labels
                .keys()
                .map(|l| format!("\"{}\"", toml_escape(l)))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroke_numbers_round_half_up_in_five_digits() {
        assert_eq!(geo_kernel::algo::stroke::reference_number(1.0), "1.0000E0");
        assert_eq!(
            geo_kernel::algo::stroke::reference_number(-0.8533333333333334),
            "-8.5333E-1"
        );
        assert_eq!(
            geo_kernel::algo::stroke::reference_number(1.03125),
            "1.0313E0"
        );
        assert_eq!(
            geo_kernel::algo::stroke::reference_number(99999.5),
            "1.0000E5"
        );
        assert_eq!(
            geo_kernel::algo::stroke::reference_number(-0.0),
            "-0.0000E0"
        );
        assert_eq!(
            geo_kernel::algo::stroke::reference_number(2.5e-10),
            "2.5000E-10"
        );
    }

    #[test]
    fn xml_doubles_use_exponents_outside_the_plain_range() {
        assert_eq!(ggb_double(4.0), "4");
        assert_eq!(ggb_double(0.5), "0.5");
        assert_eq!(ggb_double(67403403358.94), "6.740340335894E10");
        assert_eq!(ggb_double(-0.0), "0");
        assert_eq!(ggb_double(f64::NAN), "NaN");
        assert_eq!(ggb_double(f64::INFINITY), "Infinity");
        assert_eq!(ggb_double(-f64::INFINITY), "-Infinity");
        assert_eq!(ggb_double(1e-7), "1.0E-7");
        assert_eq!(ggb_double(1e100), "1.0E100");
    }

    #[test]
    fn commands_are_found() {
        assert_eq!(command_of("Midpoint(A, B)"), "Midpoint");
        assert_eq!(command_of("a = Midpoint(A, B)"), "Midpoint");
        assert_eq!(command_of("{1,2,3}*2"), "none");
        assert_eq!(command_of("Extremum((x+1)^24)"), "Extremum");
        assert_eq!(command_of("1.5E10 + 2"), "none");
        // GeoGebra's older bracket form of a call.
        assert_eq!(command_of("Length[ Segment((1, 0), (0, 0))]"), "Length");
        assert_eq!(command_of("If[a == 1, 2, 3]"), "If");
        assert_eq!(command_of("list1[2]"), "none");
    }

    #[test]
    fn equals_outside_brackets_and_strings() {
        assert_eq!(top_level_equals("a = 2"), Some(2));
        assert!(top_level_equals("If[a == 1, 2, 3]").is_none());
        assert!(top_level_equals("{1,2,3}*2").is_none());
        assert!(top_level_equals("Sqrt(\"a=b\")").is_none());
        assert!(top_level_equals("a <= 2").is_none());
        assert!(top_level_equals("f(x) = x + 1").is_some());
    }

    #[test]
    fn old_syntax_is_rewritten() {
        use super::normalize_syntax;
        assert_eq!(
            normalize_syntax("Length[ Segment((1, 0), (0, 0))]"),
            "Length( Segment((1,0),(0,0)))"
        );
        assert_eq!(normalize_syntax("If[a == 1, 2, 3]"), "If(a == 1,2,3)");
        // Indexing a list keeps its brackets; a call inside brackets too.
        assert_eq!(normalize_syntax("list1[2]"), "list1[2]");
        assert_eq!(normalize_syntax("Element[list1, 2]"), "Element(list1,2)");
        assert_eq!(normalize_syntax("g:Intersect(e1,e2)"), "g=Intersect(e1,e2)");
        // A colon that is not an assignment stays.
        assert_eq!(normalize_syntax("Text(\"a:b\")"), "Text(\"a:b\")");
        assert_eq!(normalize_syntax("Sqrt[2] + 1"), "Sqrt(2) + 1");
    }

    #[test]
    fn a_passing_and_a_failing_pair() {
        let text = concat!(
            "{\"generator\":\"ggb-harness\",\"upstream_commit\":\"c\",\"source\":\"s\"}\n",
            "{\"id\":\"t/T.java:1\",\"test\":\"m\",\"call\":\"t\",\"input\":\"1 + 1\",",
            "\"template\":\"xml\",\"context_complete\":true,\"expected\":[\"2\"],",
            "\"outputs\":[{\"label\":\"a\",\"class\":\"GeoNumeric\",\"string\":\"2\",",
            "\"object\":{\"type\":\"number\",\"defined\":true,\"value\":2.0}}]}\n",
            "{\"id\":\"t/T.java:2\",\"test\":\"m\",\"call\":\"t\",\"input\":\"1 + 2\",",
            "\"template\":\"xml\",\"context_complete\":true,\"expected\":[\"3\"],",
            "\"outputs\":[{\"label\":\"b\",\"class\":\"GeoNumeric\",\"string\":\"4\",",
            "\"object\":{\"type\":\"number\",\"defined\":true,\"value\":4.0}}]}\n"
        );
        let methods = load(text).unwrap();
        assert_eq!(methods.len(), 1);
        let mut c = Doc::Bare(Box::new(Construction::new()));
        let a = run_pair(&mut c, &methods[0].steps[0], None);
        assert!(a.disagreements.is_empty());
        assert_eq!(a.pass, Some(PassKind::ComparedValue));
        let b = run_pair(&mut c, &methods[0].steps[1], None);
        assert_eq!(b.disagreements.len(), 1);
        assert!(b.disagreements[0].why.contains("does not match"));
        assert_eq!(b.category, Some(Category::KernelMismatch));
        assert_eq!(b.pass, None);
    }

    /// A pair with no outputs passes only when the kernel also creates
    /// nothing: creating an object GeoGebra's replay never made is a gap,
    /// not a pass on the refusal's absence alone.
    #[test]
    fn a_resultless_pair_never_passes_on_a_creation() {
        let text = concat!(
            "{\"id\":\"t/T.java:1\",\"test\":\"m\",\"call\":\"t\",",
            "\"input\":\"s = 1 + 1\",\"template\":\"xml\",",
            "\"context_complete\":true,\"expected\":[],\"outputs\":[]}\n"
        );
        let methods = load(text).unwrap();
        let mut c = Doc::Bare(Box::new(Construction::new()));
        let out = run_pair(&mut c, &methods[0].steps[0], None);
        assert!(out.pass.is_none());
        assert!(
            out.disagreements[0]
                .why
                .contains("GeoGebra's replay created none"),
            "actual: {:#?}",
            out.disagreements
        );
        assert_eq!(out.category, Some(Category::KernelMismatch));
    }

    /// Both refusing the input is agreement about the error class.
    #[test]
    fn both_refusing_is_an_error_class_pass() {
        let text = concat!(
            "{\"id\":\"t/T.java:9\",\"test\":\"m\",\"call\":\"t\",",
            "\"input\":\"SetValue(f, ?)\",\"template\":\"xml\",",
            "\"context_complete\":true,\"expected\":[],\"outputs\":[],",
            "\"error\":\"AssertionError: java.lang.IllegalStateException: Please check\"}\n"
        );
        let methods = load(text).unwrap();
        let mut c = Doc::Bare(Box::new(Construction::new()));
        let out = run_pair(&mut c, &methods[0].steps[0], None);
        assert_eq!(out.pass, Some(PassKind::ErrorClass));
        assert!(out.disagreements.is_empty());
    }

    /// A step that fails on a name an earlier failed step should have
    /// created is a cascade of that step, and says which one.
    #[test]
    fn a_missing_name_after_a_failed_step_is_a_cascade() {
        let text = concat!(
            "{\"id\":\"t/T.java:1\",\"test\":\"m\",\"call\":\"t\",",
            "\"input\":\"q = Zorglub((0, 0), 3)\",\"template\":\"xml\",",
            "\"context_complete\":true,\"expected\":[\"{(-3, 0), (3, 0)}\"],",
            "\"outputs\":[{\"label\":\"q\",\"class\":\"GeoList\",\"string\":\"{(-3, 0), (3, 0)}\",",
            "\"object\":{\"type\":\"list\",\"defined\":true,\"elements\":",
            "[{\"type\":\"point\",\"defined\":true,\"x\":-3.0,\"y\":0.0},",
            "{\"type\":\"point\",\"defined\":true,\"x\":3.0,\"y\":0.0}]}}]}\n",
            "{\"id\":\"t/T.java:2\",\"test\":\"m\",\"call\":\"t\",\"input\":\"r = q + 1\",",
            "\"template\":\"xml\",\"context_complete\":true,\"expected\":[\"{-2, 4}\"],",
            "\"outputs\":[{\"label\":\"r\",\"class\":\"GeoList\",\"string\":\"{-2, 4}\",",
            "\"object\":{\"type\":\"list\",\"defined\":true,\"elements\":",
            "[{\"type\":\"number\",\"defined\":true,\"value\":-2.0},",
            "{\"type\":\"number\",\"defined\":true,\"value\":4.0}]}}]}\n"
        );
        let methods = load(text).unwrap();
        let mut c = Doc::Bare(Box::new(Construction::new()));
        let first = run_pair(&mut c, &methods[0].steps[0], None);
        assert!(first.category.is_some(), "the root step fails");
        let root = first.id.clone();
        let second = replay_method(&methods[0]).nth(1).unwrap();
        assert_eq!(second.category, Some(Category::Cascade));
        assert!(second.disagreements[0].why.contains(&root));
    }

    #[test]
    fn applications_of_functions_with_failed_producers_are_cascades() {
        // A missing function is parsed as an unknown command when applied.
        // Use an intentionally unsupported producer so new commands cannot
        // turn this negative control into a successful calculation.
        let methods = load(
            r#"{"id":"t/T.java:1","test":"m","call":"t","input":"f(x) = Zorglub(x)","template":"xml","context_complete":true,"outputs":[{"label":"f","class":"GeoFunction","string":"x"}]}
{"id":"t/T.java:2","test":"m","call":"t","input":"f(2)","template":"xml","context_complete":true,"outputs":[{"label":"a","class":"GeoNumeric","string":"2"}]}"#,
        )
        .unwrap();
        let mut steps = replay_method(&methods[0]);
        let root = steps.next().unwrap();
        assert!(root.blocks_later_steps(), "{root:?}");
        let call = steps.next().unwrap();
        assert_eq!(call.category, Some(Category::Cascade), "{call:?}");
        assert!(call.disagreements[0].why.contains(&root.id));
    }

    #[test]
    fn product_and_its_degree_are_compared_by_value() {
        let methods = load(include_str!("../../../golden/t-pairs/verified.jsonl")).unwrap();
        let product = methods
            .iter()
            .find(|m| {
                m.steps
                    .iter()
                    .any(|p| p.id == "commands/CommandsTest.java:4955")
            })
            .unwrap();
        let mut steps = replay_method(product);
        for id in [
            "commands/CommandsTest.java:4955",
            "commands/CommandsTest.java:4956",
        ] {
            let step = steps.find(|s| s.id == id).unwrap();
            assert_eq!(step.pass, Some(PassKind::ComparedValue), "{step:?}");
        }
    }

    #[test]
    fn the_combined_line_is_available_to_the_next_step() {
        let methods = load(include_str!("../../../golden/t-pairs/verified.jsonl")).unwrap();
        let method = methods
            .iter()
            .find(|m| {
                m.steps
                    .iter()
                    .any(|p| p.id == "commands/CommandsTest.java:594")
            })
            .unwrap();
        let mut steps = replay_method(method);
        // The recording omits the switch to implicit display between calls.
        // Require agreement with both snapshots without upgrading their context.
        for id in [
            "commands/CommandsTest.java:592",
            "commands/CommandsTest.java:594",
        ] {
            let step = steps.find(|s| s.id == id).unwrap();
            assert_eq!(step.pass, Some(PassKind::ContextIncomplete), "{step:?}");
            assert!(step.disagreements.is_empty(), "{step:?}");
        }
    }

    #[test]
    fn a_missing_combined_line_is_attributed_to_its_producer() {
        let methods = load(
            r#"{"id":"t/T.java:1","test":"m","call":"t","input":"combined = Zorglub(1)","template":"xml","context_complete":true,"outputs":[{"label":"combined","class":"GeoLine","string":"x = 1"}]}
{"id":"t/T.java:2","test":"m","call":"t","input":"combined","template":"xml","context_complete":true,"outputs":[{"label":"combined","class":"GeoLine","string":"x = 1"}]}"#
        ).unwrap();
        let mut steps = replay_method(&methods[0]);
        let root = steps.next().unwrap();
        assert!(root.blocks_later_steps(), "{root:?}");
        let out = steps.next().unwrap();
        assert_eq!(out.category, Some(Category::Cascade), "{out:?}");
        assert!(out.disagreements[0].why.contains(&root.id));
    }

    #[test]
    fn inline_3d_equation_intersections_are_unsupported_forms() {
        let methods = load(include_str!("../../../golden/t-pairs/verified.jsonl")).unwrap();
        let mut mismatches = Vec::new();
        for id in [
            "commands/CommandsTest.java:2223",
            "commands/CommandsTest.java:2224",
        ] {
            let method = methods
                .iter()
                .find(|m| m.steps.iter().any(|p| p.id == id))
                .unwrap();
            let out = replay_method(method).find(|out| out.id == id).unwrap();
            if out.category != Some(Category::UnsupportedForm)
                || !out.disagreements[0].why.contains("3D")
            {
                mismatches.push(out);
            }
        }
        assert!(mismatches.is_empty(), "{mismatches:?}");
    }

    #[test]
    fn distance_between_inline_planes_is_an_unsupported_form() {
        let methods = load(include_str!("../../../golden/t-pairs/verified.jsonl")).unwrap();
        let method = methods
            .iter()
            .find(|m| {
                m.steps
                    .iter()
                    .any(|p| p.id == "commands/CommandsTest.java:1376")
            })
            .unwrap();
        let steps: Vec<_> = replay_method(method).collect();
        // the 2D distances before it agree (the point and the inline polygon)
        assert!(steps[0].pass.is_some() && steps[1].pass.is_some());
        let planes = &steps[2];
        assert_eq!(planes.category, Some(Category::UnsupportedForm));
        assert!(planes.disagreements[0].why.contains("3D planes"));
    }

    /// ±Infinity is recorded as an undefined number with the sign in the
    /// string: the kernel must hold the value, being undefined is a
    /// mismatch.
    #[test]
    fn infinity_is_a_value_not_undefined() {
        let text = concat!(
            "{\"id\":\"t/T.java:5\",\"test\":\"m\",\"call\":\"t\",\"input\":\"2^1000\",",
            "\"template\":\"xml\",\"context_complete\":true,\"expected\":[\"Infinity\"],",
            "\"outputs\":[{\"label\":\"d\",\"class\":\"GeoNumeric\",\"string\":\"Infinity\",",
            "\"object\":{\"type\":\"number\",\"defined\":false}}]}\n"
        );
        let methods = load(text).unwrap();
        let mut c = Doc::Bare(Box::new(Construction::new()));
        let out = run_pair(&mut c, &methods[0].steps[0], None);
        let ok = out.pass == Some(PassKind::ComparedValue);
        let mismatch = out.category == Some(Category::KernelMismatch)
            && out.disagreements[0]
                .why
                .contains("GeoGebra records the value");
        assert!(
            ok || mismatch,
            "the kernel either holds infinity or is filed as differing: {out:?}"
        );
    }

    #[test]
    fn literal_assignments_are_recognised() {
        assert!(assigns_literal("A = (1, 2)"));
        assert!(assigns_literal("r = 5"));
        assert!(assigns_literal("t = {1, 2, 3}"));
        assert!(assigns_literal("v = (1; 2)"));
        assert!(assigns_literal("ok = true"));
        assert!(!assigns_literal("a = Midpoint(A, B)"));
        assert!(!assigns_literal("f(x) = x + 1"));
        assert!(!assigns_literal("a: 2x + 3y = 6"));
        assert!(!assigns_literal("{1,2,3} * 2"));
    }

    #[test]
    fn gaps_round_trip() {
        let toml = "[[gap]]\nid = \"a:1\"\ncategory = \"text-formatting\"\n\
                    reason = \"r\"\nmismatches = [\"A\"]\n";
        let gaps = parse_gaps(toml).unwrap();
        assert_eq!(gaps.len(), 1);
        let written = write_gaps(&gaps, toml).unwrap();
        let again = parse_gaps(&written).unwrap();
        assert_eq!(format!("{gaps:?}"), format!("{again:?}"));

        let marked = toml.replace("category", "phase = 2\nphase_step = \"4\"\ncategory");
        let written = write_gaps(&gaps, &marked).unwrap();
        assert!(written.ends_with(&format!("{marked}\n")));
    }
}
