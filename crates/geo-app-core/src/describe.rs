//! Algebra-view text for objects: numbers rounded to two decimals, line,
//! circle and conic equations. No UI types.

use crate::text::{self, Label};
use geo_kernel::kernel::control::NumberRounding;
use geo_kernel::kernel::{Construction, Id, Value};
use geo_kernel::ConicData;
use std::cell::Cell;

/// How the document writes its numbers, angles and points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub rounding: NumberRounding,
    /// 0 degrees, 1 radians, 2 degrees, minutes and seconds.
    pub angle_unit: u8,
    /// 0 `A = (x, y)`, 1 `A(x | y)`, 2 `A: (x, y)`.
    pub coordinates: u8,
    /// How an angle of 90° is marked: 0 not, 1 a square, 2 a dot, 3 an L.
    pub right_angle: u8,
    /// The rows of the algebra view: 0 the value, 1 and 2 the definition,
    /// 3 both.
    pub algebra: u8,
    /// The font size of the document in points (`App.getFontSize`): of the
    /// labels, of the texts relative to it, and of the axis numbers.
    pub font_size: u8,
}

impl Default for Format {
    fn default() -> Self {
        Self::FACTORY
    }
}

impl Format {
    const FACTORY: Self = Self {
        rounding: NumberRounding::Decimals(2),
        angle_unit: 0,
        coordinates: 0,
        right_angle: 1,
        algebra: 3,
        font_size: 16,
    };
}

thread_local! {
    static FORMAT: Cell<Format> = const { Cell::new(Format::FACTORY) };
}

/// Keeps a format in use until it is dropped.
pub struct InUse(Format);

impl Drop for InUse {
    fn drop(&mut self) {
        FORMAT.set(self.0);
    }
}

/// Writes every number of this thread in `format` from now on.
#[must_use]
pub fn in_format(format: Format) -> InUse {
    InUse(FORMAT.replace(format))
}

pub(crate) fn format_in_use() -> Format {
    FORMAT.get()
}

/// The coordinates of a point in the style of the document.
pub fn coordinates(x: f64, y: f64) -> String {
    match format_in_use().coordinates {
        // `Kernel.COORD_STYLE_AUSTRIAN`
        1 => format!("({} | {})", n2(x), n2(y)),
        _ => format!("({}, {})", n2(x), n2(y)),
    }
}

/// How a right angle is marked.
pub fn right_angle_style() -> u8 {
    format_in_use().right_angle
}

/// The size of the labels and the base of the texts (`EuclidianView.fontPoint`).
pub fn font_size() -> f32 {
    f32::from(format_in_use().font_size)
}

/// What the rows of the algebra view show.
pub fn algebra_style() -> u8 {
    format_in_use().algebra
}

/// What stands between the name of a point and its coordinates.
pub fn point_sign(label: &str) -> String {
    match format_in_use().coordinates {
        1 => label.to_owned(),
        2 => format!("{label}: "),
        _ => format!("{label} = "),
    }
}

/// The rounding of the document, two decimals if it says nothing, with
/// trailing zeros removed and never a negative zero.
pub fn n2(v: f64) -> String {
    if v.is_nan() {
        return "?".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf" } else { "-inf" }.into();
    }
    let rounding = format_in_use().rounding;
    if rounding != NumberRounding::Decimals(2) {
        return match v {
            // the sign of pi stands for no other number here
            std::f64::consts::PI => rounding.text(v.next_up()),
            v => rounding.text(v),
        };
    }
    let s = format!("{v:.2}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    };
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

/// `v` with every digit needed to read the same number back, never `-0`:
/// the coordinates of a point placed by a click keep full precision
/// (`EuclidianControllerCompanion.createNewPoint` stores the position as
/// it is; only the algebra view rounds, to two decimals, see [`n2`]).
pub fn exact(v: f64) -> String {
    // Adding zero turns -0 into 0.
    format!("{}", v + 0.0)
}

/// `value` as a term appended after `y = ` or `x`: `+ 3.75` / `- 3.75`.
fn signed_tail(v: f64) -> Option<String> {
    let s = n2(v);
    if s == "0" {
        None
    } else if let Some(rest) = s.strip_prefix('-') {
        Some(format!(" - {rest}"))
    } else {
        Some(format!(" + {s}"))
    }
}

/// The equation of `a*x + b*y + c = 0`: `y = -0.12x + 3.75`, or `x = -5.64`
/// when the line is vertical.
pub fn line_equation(a: f64, b: f64, c: f64) -> String {
    let Some([_, unit_b, _]) = geo_kernel::algo::unit_normal_coefficients([a, b, 0.0]) else {
        return "?".into();
    };
    // Vertical when the slope would be beyond what the display can show.
    if unit_b.abs() <= 1e-9 {
        return format!("x = {}", n2(-c / a));
    }
    let slope = -a / b;
    let intercept = -c / b;
    let slope_text = match n2(slope).as_str() {
        "0" => None,
        "1" => Some("x".to_owned()),
        "-1" => Some("-x".to_owned()),
        s => Some(format!("{s}x")),
    };
    match (slope_text, signed_tail(intercept)) {
        (None, _) => format!("y = {}", n2(intercept)),
        (Some(s), None) => format!("y = {s}"),
        (Some(s), Some(tail)) => format!("y = {s}{tail}"),
    }
}

/// `(x - 1)² + (y + 2)² = 9`; a zero centre coordinate gives a bare `x²`.
pub fn circle_equation(cx: f64, cy: f64, r: f64) -> String {
    fn square(var: &str, centre: f64) -> String {
        match n2(centre).as_str() {
            "0" => format!("{var}²"),
            s => match s.strip_prefix('-') {
                Some(rest) => format!("({var} + {rest})²"),
                None => format!("({var} - {s})²"),
            },
        }
    }
    format!("{} + {} = {}", square("x", cx), square("y", cy), n2(r * r))
}

/// The implicit equation of a conic, `x² + 2y² = 4`, in the form the
/// reference shows by default (see `geo_kernel::equation`).
pub fn conic_equation(d: &ConicData) -> String {
    geo_kernel::equation::conic_equation(d, &n2)
}

/// The text after `=` for the object `id`: [`value_text`] of its value, or
/// the equation of a conic, whose value alone does not hold it. A function
/// has no text of its own: its row shows its definition.
pub fn object_text(c: &Construction, id: Id) -> String {
    if matches!(
        c.kind(id),
        geo_kernel::Kind::Function | geo_kernel::Kind::FunctionNVar | geo_kernel::Kind::List
    ) {
        if let Some(value) = c.symbolic_value(id) {
            return value;
        }
    }
    if matches!(
        c.kind(id),
        geo_kernel::Kind::Line
            | geo_kernel::Kind::Ray
            | geo_kernel::Kind::Circle
            | geo_kernel::Kind::Conic
    ) && c.equation_form(id).is_some()
    {
        if let Some(equation) = c.formatted_equation(id) {
            return equation;
        }
    }
    // a point or a vector in the complex or the polar coordinate style
    // prints in it, as in the reference's algebra view
    if let Some(value) = c.coordinate_value(id) {
        return value;
    }
    match c.value(id) {
        Value::ImplicitCurve => c.formatted_equation(id).unwrap_or_default(),
        Value::Conic { .. } => match c.conic(id) {
            Some(d) => conic_equation(&d),
            None => text::label(Label::Undefined).into(),
        },
        Value::Function | Value::FunctionNVar => String::new(),
        Value::InputBox => c.input_box_text(id).into_owned(),
        // `GeoButton.toValueString`
        Value::Button => String::new(),
        Value::List { .. } => {
            let mut text = String::new();
            if let Some(list) = c.elements(id) {
                let mut remaining = 256;
                list_value(c, list, &mut remaining, &mut text);
            }
            text
        }
        Value::Text => c.text(id).unwrap_or_default().to_owned(),
        // `GeoLocusStroke.toString` gives the label
        // `DescriptionMode.DEFINITION`
        _ if c.turtle(id).is_some() => "Turtle()".into(),
        Value::Image | Value::PenStroke { .. } => c.label(id).to_owned(),
        Value::Arc { length } => n2(length),
        Value::Sector { area } => n2(area),
        Value::Locus { .. } => locus_text(c, id),
        Value::PieChart => "PieChart".into(),
        // `GeoCurveCartesian.toValueString`
        Value::Curve { .. } => c.curve_text(id).unwrap_or_else(|| "?".into()),
        Value::Number(value) if c.has_slider_bounds(id) => c.format_display_number(value),
        v => value_text(&v),
    }
}

fn locus_text(c: &Construction, id: Id) -> String {
    use geo_kernel::{Def, LocusDef};
    if let Some(source) = c.construction_source(id) {
        return source.to_owned();
    }
    let label = |id| c.label(id);
    match c.def(id) {
        Def::Locus(LocusDef::Path { point, mover }) => {
            format!("Locus({}, {})", label(point), label(mover))
        }
        Def::Locus(LocusDef::Slider { point, slider }) => {
            format!("Locus({}, {})", label(point), label(slider))
        }
        Def::Locus(LocusDef::Ode { point, source }) => {
            format!("SolveODE({}, {})", label(source), label(point))
        }
        Def::Locus(LocusDef::SlopeField(source)) => format!("SlopeField({})", label(source)),
        _ => c.label(id).to_owned(),
    }
}

fn bounded_list_text(text: &str) -> &str {
    text.char_indices()
        .nth(128)
        .map_or(text, |(at, _)| &text[..at])
}

fn list_value(
    c: &Construction,
    list: geo_kernel::expr::List<'_>,
    remaining: &mut usize,
    text: &mut String,
) {
    use geo_kernel::expr::Element;
    text.push('{');
    for (i, element) in list.iter().enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        if *remaining == 0 {
            text.push('…');
            break;
        }
        *remaining -= 1;
        match element {
            Element::List(nested) => list_value(c, nested, remaining, text),
            Element::Text(s) => {
                use std::fmt::Write;
                let s = bounded_list_text(s);
                let _ = write!(text, "{s:?}");
            }
            Element::Value(_, Value::Bool(value)) => {
                text.push_str(if value { "true" } else { "false" });
            }
            Element::Value(geo_kernel::Kind::Angle, Value::Number(angle)) => {
                text.push_str(&degrees(angle));
            }
            Element::Value(_, value) => {
                if let Some(object) = list.object(i) {
                    let value = object_text(c, object);
                    text.push_str(bounded_list_text(&value));
                } else {
                    text.push_str(&value_text(&value));
                }
            }
        }
    }
    text.push('}');
}

/// The row value of an object of a kind the window does not know yet: a
/// kernel that gains a kind must not make its objects vanish. Such an object
/// keeps its algebra row (label, definition and this text); the drawing and
/// picking skip it.
pub const NOT_DRAWN_YET: &str = text::label(Label::NotDrawnYet);

/// Whether the window knows how to show a value: every variant the kernel
/// has today. `Value` is `#[non_exhaustive]`; a variant added later is not
/// known and its row says so (see [`NOT_DRAWN_YET`]). One match, no
/// allocation.
pub fn is_known(v: &Value) -> bool {
    matches!(
        v,
        Value::Undefined
            | Value::Point { .. }
            | Value::Vector { .. }
            | Value::Number(_)
            | Value::Bool(_)
            | Value::Line { .. }
            | Value::Ray { .. }
            | Value::Segment { .. }
            | Value::Circle { .. }
            | Value::Polygon { .. }
            | Value::PolyLine { .. }
            | Value::Conic { .. }
            | Value::Arc { .. }
            | Value::Sector { .. }
            | Value::Locus { .. }
            | Value::Function
            | Value::FunctionNVar
            | Value::ImplicitCurve
            | Value::Curve { .. }
            | Value::Text
            | Value::InputBox
            | Value::Button
            | Value::List { .. }
            | Value::Image
            | Value::PieChart
            | Value::PenStroke { .. }
    )
}

/// The text after `=` in the second line of a dependent object's row.
pub fn value_text(v: &Value) -> String {
    match *v {
        Value::Undefined => text::label(Label::Undefined).into(),
        Value::Point { x, y } => coordinates(x, y),
        Value::Vector { x, y } => format!("({}, {})", n2(x), n2(y)),
        Value::Number(n) => n2(n),
        Value::Line { a, b, c } | Value::Ray { a, b, c, .. } => line_equation(a, b, c),
        Value::Segment { x1, y1, x2, y2 } => n2((x2 - x1).hypot(y2 - y1)),
        Value::Circle { cx, cy, r } => circle_equation(cx, cy, r),
        // A polygon shows its area, a polyline its length.
        Value::Polygon { area } => n2(area.abs()),
        Value::PolyLine { length } => n2(length),
        // `GeoBoolean.toValueString`
        Value::Bool(value) => if value { "true" } else { "false" }.into(),
        // A kind added to the kernel later keeps its row with this text.
        #[allow(unreachable_patterns)]
        _ => NOT_DRAWN_YET.into(),
    }
}

/// An angle given in radians in the unit of the document: `45°`,
/// `0.79 rad`, `33°41'24"`.
pub fn degrees(radians: f64) -> String {
    match format_in_use().angle_unit {
        1 => return format!("{} rad", n2(radians)),
        2 if radians.is_finite() => return minutes(radians),
        _ => {}
    }
    format!("{}°", n2(radians.to_degrees()))
}

/// An angle typed in the unit of the document, in radians: `45`, `45°`,
/// `0.79 rad`, `33°41'24"` (degrees, minutes and seconds also with `''`).
/// A bare number is in the unit of the document.
pub fn parse_angle(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    let number = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    if let Some(radians) = text.strip_suffix("rad") {
        return number(radians);
    }
    if !text.contains(['°', '\'', '"']) {
        let value = number(&text)?;
        return Some(if format_in_use().angle_unit == 1 {
            value
        } else {
            value.to_radians()
        });
    }
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest.to_owned()),
        None => (1.0, text.clone()),
    };
    let text = text.replace("''", "\"");
    let mut degrees = 0.0;
    let mut rest = text.as_str();
    for (mark, size) in [('°', 1.0), ('\'', 60.0), ('"', 3600.0)] {
        if let Some((part, after)) = rest.split_once(mark) {
            degrees += number(part)? / size;
            rest = after;
        }
    }
    if !rest.trim().is_empty() {
        return None;
    }
    Some(sign * f64::to_radians(degrees))
}

/// The unit angles are written in: 0 degrees, 1 radians, 2 degrees,
/// minutes and seconds.
pub fn angle_unit() -> u8 {
    format_in_use().angle_unit
}

/// `MyDoubleDegreesMinutesSeconds.Value`, with a quotation mark for the
/// sign of seconds, which the fonts of the window do not have.
fn minutes(radians: f64) -> String {
    let sign = if radians < -1e-12 { "-" } else { "" };
    let value = (radians * 180.0 / std::f64::consts::PI).abs();
    let mut degrees = value.trunc();
    let rest = (value - degrees) * 60.0;
    let mut minutes = rest.trunc();
    let mut seconds = (rest - minutes) * 60.0;
    // `DoubleUtil.checkInteger`
    if (seconds - seconds.round()).abs() < 1e-8 {
        seconds = seconds.round();
    }
    if seconds == 60.0 {
        seconds = 0.0;
        minutes += 1.0;
    }
    if minutes >= 60.0 {
        minutes -= 60.0;
        degrees += 1.0;
    }
    format!("{sign}{}°{}'{}\"", n2(degrees), n2(minutes), n2(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_are_typed_in_the_unit_of_the_document() {
        let degree = std::f64::consts::PI / 180.0;
        for (unit, text, radians) in [
            (0, "45", 45.0 * degree),
            (0, "45°", 45.0 * degree),
            (0, "0.5 rad", 0.5),
            (1, "0.5", 0.5),
            (1, "90°", 90.0 * degree),
            (
                2,
                "33°41'24\"",
                (33.0 + 41.0 / 60.0 + 24.0 / 3600.0) * degree,
            ),
            (2, "-1°30'", -1.5 * degree),
            (2, "2°0'36''", (2.0 + 36.0 / 3600.0) * degree),
        ] {
            let _format = in_format(Format {
                angle_unit: unit,
                ..Format::default()
            });
            let parsed = parse_angle(text).unwrap();
            assert!((parsed - radians).abs() < 1e-12, "{text}: {parsed}");
        }
        for wrong in ["", "x", "1°x", "rad"] {
            assert_eq!(parse_angle(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_format_of_the_document_is_used_while_it_is_kept() {
        let half = std::f64::consts::FRAC_PI_6;
        {
            let _format = in_format(Format {
                rounding: NumberRounding::Decimals(4),
                angle_unit: 1,
                coordinates: 1,
                ..Format::default()
            });
            assert_eq!(n2(1.0 / 3.0), "0.3333");
            assert_eq!(degrees(half), "0.5236 rad");
            assert_eq!(value_text(&Value::Point { x: 1.0, y: 2.5 }), "(1 | 2.5)");
            assert_eq!(point_sign("A"), "A");
        }
        {
            let _format = in_format(Format {
                rounding: NumberRounding::SignificantFigures(3),
                angle_unit: 2,
                coordinates: 2,
                ..Format::default()
            });
            assert_eq!(n2(1234.0), "1230");
            assert_eq!(point_sign("A"), "A: ");
        }
        assert_eq!(n2(1.0 / 3.0), "0.33");
        assert_eq!(degrees(half), "30°");
        let _format = in_format(Format {
            angle_unit: 2,
            ..Format::default()
        });
        assert_eq!(degrees(half), "30°0'0\"");
        assert_eq!(degrees(33.69f64.to_radians()), "33°41'24\"");
        assert_eq!(degrees(-1.0f64.to_radians()), "-1°0'0\"");
    }

    #[test]
    fn angles_are_shown_in_degrees() {
        assert_eq!(degrees(std::f64::consts::FRAC_PI_4), "45°");
        assert_eq!(degrees(std::f64::consts::PI), "180°");
    }

    #[test]
    fn numbers_have_two_decimals_and_no_negative_zero() {
        assert_eq!(n2(-5.644), "-5.64");
        assert_eq!(n2(3.3), "3.3");
        assert_eq!(n2(4.0), "4");
        assert_eq!(n2(-0.004), "0");
        assert_eq!(n2(-0.0), "0");
        assert_eq!(n2(0.005), "0.01");
        assert_eq!(n2(1234.5678), "1234.57");
        assert_eq!(n2(f64::NAN), "?");
    }

    /// Was `clicked_points_round_trip_to_a_quarter_pixel` (the stored value
    /// was rounded by zoom): a clicked point keeps full precision (G3).
    #[test]
    fn clicked_points_round_trip_exactly() {
        for x in [1.234567891, -0.000049, 1e-9, 123456.7, 2.0, 0.1 + 0.2] {
            let back: f64 = exact(x).parse().unwrap();
            assert_eq!(back, x);
        }
        assert_eq!(exact(2.0), "2");
        assert_eq!(exact(-0.0), "0");
        assert_eq!(exact(-1.5), "-1.5");
    }

    #[test]
    fn lines_show_slope_intercept_form() {
        // Through (-5.64, 4.44) and (3.3, 3.34): the reference line f.
        let (x1, y1, x2, y2) = (-5.64, 4.44, 3.3, 3.34);
        let (a, b) = (y1 - y2, x2 - x1);
        let c = -(a * x1 + b * y1);
        // The intercept is 3.746..., which rounds to 3.75.
        assert_eq!(line_equation(a, b, c), "y = -0.12x + 3.75");
    }

    #[test]
    fn vertical_horizontal_and_special_slopes() {
        assert_eq!(line_equation(1.0, 0.0, 5.64), "x = -5.64");
        assert_eq!(line_equation(-2.0, 0.0, -2.0), "x = -1");
        assert_eq!(line_equation(0.0, 1.0, -3.0), "y = 3");
        assert_eq!(line_equation(0.0, 2.0, 0.0), "y = 0");
        assert_eq!(line_equation(-1.0, 1.0, 0.0), "y = x");
        assert_eq!(line_equation(-1.62e308, 1.62e308, 0.0), "y = x");
        assert_eq!(line_equation(1.0, 1.0, 0.0), "y = -x");
        assert_eq!(line_equation(-2.0, 1.0, 3.0), "y = 2x - 3");
        assert_eq!(line_equation(0.0, 0.0, 1.0), "?");
    }

    #[test]
    fn fit_line_algebra_shows_the_explicit_equation_through_scale_edits() {
        use crate::workbench::Workbench;
        use geo_kernel::kernel::EquationForm;

        let mut w = Workbench::from_script(
            "n = 0\nt = 9*10^n\nA = (-t,-t)\nB = (t,t)\ng = FitLine({A,B})\nh = FitLineX({A,B})",
        )
        .unwrap();
        let n = w.construction().id("n").unwrap();
        for exponent in [153.0, 0.0, 153.0] {
            assert!(w.set_number(n, exponent));
            let c = w.construction();
            for name in ["g", "h"] {
                let id = c.id(name).unwrap();
                assert_eq!(c.equation_form(id), Some(&EquationForm::Explicit));
                assert_eq!(object_text(c, id), "y = x");
            }
        }
    }

    #[test]
    fn nearly_vertical_lines_are_vertical() {
        assert_eq!(line_equation(1.0, 1e-12, -2.0), "x = 2");
    }

    #[test]
    fn circles_show_the_centre_form() {
        assert_eq!(circle_equation(1.0, -2.0, 3.0), "(x - 1)² + (y + 2)² = 9");
        assert_eq!(circle_equation(0.0, 0.0, 1.5), "x² + y² = 2.25");
        assert_eq!(circle_equation(-0.001, 2.0, 1.0), "x² + (y - 2)² = 1");
    }

    #[test]
    fn values_per_kind() {
        assert_eq!(
            value_text(&Value::Point { x: 4.92, y: -2.14 }),
            "(4.92, -2.14)"
        );
        assert_eq!(value_text(&Value::Number(2.0)), "2");
        assert_eq!(
            value_text(&Value::Segment {
                x1: 0.0,
                y1: 0.0,
                x2: 3.0,
                y2: 4.0
            }),
            "5"
        );
        assert_eq!(value_text(&Value::Vector { x: 1.0, y: -0.0 }), "(1, 0)");
        assert_eq!(value_text(&Value::Undefined), "niezdefiniowany");
    }

    #[test]
    fn a_complex_or_polar_point_shows_its_style() {
        let c = geo_kernel::script::load(
            "A = 1 + 2i\nB = (1; 30\u{b0})\nC = (1, 2)\nv = (1, 2)\nw = ToComplex(v)",
        )
        .unwrap();
        assert_eq!(object_text(&c, c.id("A").unwrap()), "1 + 2\u{3af}");
        assert_eq!(object_text(&c, c.id("B").unwrap()), "(1; 30\u{b0})");
        assert_eq!(object_text(&c, c.id("C").unwrap()), "(1, 2)");
        assert_eq!(object_text(&c, c.id("w").unwrap()), "1 + 2\u{3af}");
    }
}

#[cfg(test)]
#[test]
fn input_box_algebra_value_follows_linked_object() {
    let mut c =
        geo_kernel::script::load("A = (2, 3)\npoint = $inputBox(A, _)\nempty = $inputBox(, _)")
            .unwrap();
    let point = c.id("point").unwrap();
    assert_eq!(object_text(&c, point), "(2, 3)");
    assert_eq!(object_text(&c, c.id("empty").unwrap()), "");
    c.move_point(c.id("A").unwrap(), 4.0, 5.0).unwrap();
    assert_eq!(object_text(&c, point), "(4, 5)");
}

#[cfg(test)]
#[test]
fn canvas_list_algebra_formats_members_as_values() {
    // lists-lit-004 and lists-lit-010 contain anonymous and referenced points.
    let c = geo_kernel::script::load("A = (1, 2)\nl = {A, (3, 4), 3, {false, \"text\"}}").unwrap();
    assert_eq!(
        object_text(&c, c.id("l").unwrap()),
        "{(1, 2), (3, 4), 3, {false, \"text\"}}"
    );
}

#[cfg(test)]
#[test]
fn canvas_remaining_conic_parts_and_locus_have_algebra_values() {
    let c = geo_kernel::script::load(
        "A = (0, 0)\nB = (2, 0)\nC = (0, 2)\na = CircularArc(A, B, C)\ns = CircularSector(A, B, C)\n\
         k = Circle(A, B)\nP = Point(k)\nQ = Midpoint(P, A)\nl = Locus(Q, P)",
    )
    .unwrap();
    assert_eq!(object_text(&c, c.id("a").unwrap()), "3.14");
    assert_eq!(object_text(&c, c.id("s").unwrap()), "3.14");
    assert_eq!(object_text(&c, c.id("l").unwrap()), "Locus(Q, P)");
}
