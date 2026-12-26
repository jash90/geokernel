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
    // The axes and coordinates use the numeric form of pi.
    let value = if v == std::f64::consts::PI {
        v.next_up()
    } else {
        v
    };
    format_in_use().rounding.text(value)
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

/// `(x - 1)² + (y + 2)² = 9`; a zero centre coordinate gives a bare `x²`
/// (`GeoQuadricND.buildSphereNDString`: zero within `1e-8`, so a centre
/// that only rounds to zero shows `(x - 0)²`).
pub fn circle_equation(cx: f64, cy: f64, r: f64) -> String {
    fn square(var: &str, centre: f64) -> String {
        if centre.abs() < geo_kernel::tol::STANDARD_PRECISION {
            return format!("{var}²");
        }
        // `Kernel.formatSigned(-centre)`
        if centre > 0.0 {
            format!("({var} - {})²", n2(centre))
        } else {
            format!("({var} + {})²", n2(-centre))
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
    // a number in symbolic mode shows its fraction or surd
    if let Some(value) = c.symbolic_display_string(id) {
        return value;
    }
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
    ) && (c.equation_form(id).is_some()
        || matches!(c.def(id), geo_kernel::Def::Conditional { .. })
        || c.kind(id) == geo_kernel::Kind::Ray
        || matches!(c.value(id), Value::Circle { r, .. } if r.abs() < geo_kernel::tol::STANDARD_PRECISION))
    {
        if let Some(equation) = c.displayed_equation(id) {
            return equation;
        }
    }
    // a point or a vector in the complex or the polar coordinate style
    // prints in it, as in the reference's algebra view
    if let Some(value) = c.coordinate_value(id) {
        return value;
    }
    match c.value(id) {
        Value::Undefined if c.point_at_infinity(id).is_some() => {
            // `GeoPoint.toValueString` for a projective point at infinity.
            "?".into()
        }
        Value::ImplicitCurve => c.displayed_equation(id).unwrap_or_default(),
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
                let mut remaining = LIST_VALUE_TEXT_WORK;
                let fractions = c.symbolic_list_numbers(id, remaining);
                list_value(
                    c,
                    list,
                    &mut remaining,
                    &mut text,
                    &fractions,
                    &mut Vec::new(),
                );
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
    use geo_kernel::{Def, Kind, LocusDef};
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
        Def::Locus(LocusDef::Numeric(_)) => c
            .command_source(id)
            .and_then(geo_kernel::script::split_call)
            .map(|(command, args)| {
                let args: Vec<_> = args
                    .into_iter()
                    .map(|arg| {
                        if let Some(name) = arg.strip_prefix('-') {
                            if c.id(name)
                                .is_some_and(|id| c.kind(id) == Kind::FunctionNVar)
                            {
                                return format!("-{name}(x, y)");
                            }
                        }
                        arg.to_owned()
                    })
                    .collect();
                format!("{command}({})", args.join(", "))
            })
            .unwrap_or_else(|| c.label(id).to_owned()),
        _ => c.label(id).to_owned(),
    }
}

const LIST_VALUE_TEXT_WORK: usize = 4096;
const LIST_VALUE_TEXT_BYTES: usize = 32 * 1024;

fn append_list_value(out: &mut String, value: &str) {
    let remaining = LIST_VALUE_TEXT_BYTES.saturating_sub(out.len());
    if value.len() > remaining {
        out.push_str(&value[..value.floor_char_boundary(remaining)]);
        out.push('…');
    } else {
        out.push_str(value);
    }
}

fn list_value(
    c: &Construction,
    list: geo_kernel::expr::List<'_>,
    remaining: &mut usize,
    text: &mut String,
    fractions: &std::collections::BTreeMap<Vec<usize>, String>,
    path: &mut Vec<usize>,
) {
    use geo_kernel::expr::Element;
    text.push('{');
    for (i, element) in list.iter().enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        let cost = match element {
            Element::Value(
                geo_kernel::Kind::Number
                | geo_kernel::Kind::Angle
                | geo_kernel::Kind::Boolean
                | geo_kernel::Kind::Segment,
                _,
            ) => 1,
            Element::Text(_) | Element::List(_) => 4,
            // Preserve the work limit for longer geometric values.
            Element::Value(..) => 16,
        };
        if *remaining < cost || text.len() >= LIST_VALUE_TEXT_BYTES {
            text.push('…');
            break;
        }
        *remaining -= cost;
        if !fractions.is_empty() {
            path.push(i);
        }
        match element {
            Element::List(nested) => {
                if let Some(id) = list.object(i) {
                    // A named list retains its own mode and definitions.
                    let own = c.symbolic_list_numbers(id, *remaining);
                    list_value(c, nested, remaining, text, &own, &mut Vec::new());
                } else {
                    list_value(c, nested, remaining, text, fractions, path);
                }
            }
            Element::Text(s) => {
                // GeoText.toOutputValueString surrounds the content with quotes.
                text.push('"');
                append_list_value(text, s);
                text.push('"');
            }
            Element::Value(_, Value::Bool(value)) => {
                text.push_str(if value { "true" } else { "false" });
            }
            Element::Value(geo_kernel::Kind::Angle, Value::Number(angle)) => {
                text.push_str(&degrees(angle));
            }
            Element::Value(geo_kernel::Kind::Point, Value::Undefined) => {
                use geo_kernel::algo::point::CoordMode;
                let mode = list.object(i).and_then(|id| c.coordinate_mode(id));
                match mode {
                    Some(CoordMode::Complex) => text.push('?'),
                    Some(CoordMode::Polar) => text.push_str("(?; ?)"),
                    _ => text.push_str(&coordinates(f64::NAN, f64::NAN)),
                }
            }
            Element::Value(_, Value::Undefined | Value::HomogeneousPoint { z: 0.0, .. }) => {
                text.push('?');
            }
            Element::Value(_, value) => {
                if matches!(value, Value::Function | Value::FunctionNVar) {
                    if let Some(function) = list.copied_function_text(c, i, remaining) {
                        append_list_value(text, &function);
                    }
                } else if let Some(object) = list.object(i) {
                    append_list_value(text, &object_text(c, object));
                } else if let Some(fraction) = fractions.get(path.as_slice()) {
                    append_list_value(text, fraction);
                } else if let Value::Ray { a, b, c: d, .. } = value {
                    append_list_value(text, &c.displayed_ray_equation(a, b, d));
                } else if let (Value::Conic { .. }, Some(conic)) = (value, list.conic_at(c, i)) {
                    append_list_value(text, &conic_equation(&conic));
                } else {
                    append_list_value(text, &value_text(&value));
                }
            }
        }
        path.pop();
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
        // a radius within `1e-8` makes a single point, which shows its
        // implicit equation (`GeoQuadricND.setSphereNDMatrix`)
        Value::Circle { cx, cy, r } if r.abs() < geo_kernel::tol::STANDARD_PRECISION => {
            conic_equation(&ConicData::circle(cx, cy, 0.0))
        }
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
        2 if radians.is_finite() => {
            return geo_kernel::kernel::angle::degrees_minutes_seconds(radians, n2)
        }
        _ => {}
    }
    format!("{}°", n2(radians.to_degrees()))
}

/// An angle typed in the unit of the document, in radians: `45`, `45°`,
/// `0.79 rad`, `33°41'24″` (degrees, minutes and seconds also with primes,
/// `''` or a quotation mark).
/// A bare number is in the unit of the document.
pub fn parse_angle(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    let number = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    if let Some(radians) = text.strip_suffix("rad") {
        return number(radians);
    }
    let text = text.replace('\u{2032}', "'").replace('\u{2033}', "\"");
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
            (2, "2°0′36″", (2.0 + 36.0 / 3600.0) * degree),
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
    fn symbolic_lists_show_anonymous_fractions_and_keep_named_numbers_independent() {
        use crate::workbench::Workbench;
        let xml = br#"<geogebra format="5.0">
            <kernel><decimals val="2"/><algebraStyle val="0"/></kernel>
            <construction>
                <expression label="a" exp="1 / 3"/>
                <element type="numeric" label="a"><value val="0.3333333333333333"/></element>
                <expression label="L" exp="{1/3, 4/6, a, {3/4, -1/2}, 0.123456}"/>
                <element type="list" label="L"><symbolic val="true"/></element>
                <expression label="M" exp="{1/3, 4/6}"/>
                <element type="list" label="M"/>
                <expression label="P" exp="{1/4, M, L}"/>
                <element type="list" label="P"/>
            </construction>
        </geogebra>"#;
        let mut wb = Workbench::default();
        wb.load_for_export(xml, "symbolic list").unwrap();
        let check = |wb: &mut Workbench| {
            let rows = wb.rows();
            let head = |label: &str| {
                rows.iter()
                    .find(|row| row.label == label)
                    .unwrap()
                    .head
                    .as_str()
            };
            assert_eq!(head("L"), "L = {1 / 3, 2 / 3, 0.33, {3 / 4, -1 / 2}, 0.12}");
            assert_eq!(head("M"), "M = {0.33, 0.67}");
            assert_eq!(
                head("P"),
                "P = {0.25, {0.33, 0.67}, {1 / 3, 2 / 3, 0.33, {3 / 4, -1 / 2}, 0.12}}"
            );
        };
        check(&mut wb);
        let mut reopened = Workbench::default();
        reopened
            .load_for_export(&wb.export_ggb(None).unwrap(), "symbolic.ggb")
            .unwrap();
        check(&mut reopened);
    }

    #[test]
    fn symbolic_list_property_switches_algebra_rows_and_survives_undo_and_save() {
        use crate::properties::Field::Symbolic;
        use crate::workbench::Workbench;

        let mut wb = Workbench::from_script(
            "L = {1/3, 2/3}\nM = {{1/3}, {2/3}}\nN = {1, true}\nP = {(0, 0), (1, 1)}\nE = {}",
        )
        .unwrap();
        let c = wb.construction();
        for label in ["L", "M"] {
            assert!(Symbolic.supports(c, c.id(label).unwrap()));
        }
        for label in ["N", "P", "E"] {
            assert!(!Symbolic.supports(c, c.id(label).unwrap()));
        }
        let check = |wb: &mut Workbench, label: &str, expected: &str| {
            let row = wb.rows().iter().find(|row| row.label == label).unwrap();
            let text = row.value.as_deref().unwrap_or(&row.head);
            assert!(text.ends_with(expected), "{text}");
        };
        check(&mut wb, "L", "{0.33, 0.67}");
        wb.edit_property(&["L".into(), "M".into()], Symbolic, "true", None)
            .unwrap();
        check(&mut wb, "L", "{1 / 3, 2 / 3}");
        check(&mut wb, "M", "{{1 / 3}, {2 / 3}}");
        assert!(wb.undo());
        check(&mut wb, "L", "{0.33, 0.67}");
        assert!(wb.redo());
        check(&mut wb, "L", "{1 / 3, 2 / 3}");
        let mut reopened = Workbench::default();
        reopened
            .load_for_export(&wb.export_ggb(None).unwrap(), "list.ggb")
            .unwrap();
        check(&mut reopened, "L", "{1 / 3, 2 / 3}");
        reopened
            .edit_property(&["L".into()], Symbolic, "false", None)
            .unwrap();
        check(&mut reopened, "L", "{0.33, 0.67}");
    }

    #[test]
    fn symbolic_list_can_switch_off_when_its_named_first_child_is_decimal() {
        use crate::properties::Field::Symbolic;
        use crate::workbench::Workbench;

        let mut wb = Workbench::from_script("a = 1/3\nL = {a, 2/3}").unwrap();
        for (setting, expected) in [("true", "{0.33, 2 / 3}"), ("false", "{0.33, 0.67}")] {
            wb.edit_property(&["L".into()], Symbolic, setting, None)
                .unwrap();
            let c = wb.construction();
            let list = c.id("L").unwrap();
            assert_eq!(wb.property_value(list, Symbolic), "false");
            assert_eq!(object_text(c, list), expected);
        }
    }

    /// GeoList.appendElements passes its caller's template to each number.
    /// The list's own decimals reach only unnamed TextProperties children.
    #[test]
    fn numeric_list_items_follow_the_document_even_when_the_list_saves_decimals() {
        use crate::options::Opt;
        use crate::properties::Field;
        use crate::workbench::Workbench;

        let xml = br#"<geogebra format="5.0">
            <kernel><decimals val="2"/><algebraStyle val="0"/></kernel>
            <construction>
                <expression label="L" exp="{12.34567, 0.123456}"/>
                <element type="list" label="L"><decimals val="4"/></element>
            </construction>
        </geogebra>"#;
        let mut wb = Workbench::default();
        wb.load_bytes(xml, "rounding.ggb").unwrap();
        let check = |wb: &mut Workbench, expected: &str| {
            let c = wb.construction();
            let id = c.id("L").unwrap();
            assert_eq!(
                c.appearance(id).input_rounding,
                Some(NumberRounding::Decimals(4))
            );
            assert!(!Field::Rounding.supports(c, id));
            let row = wb.rows().iter().find(|row| row.label == "L").unwrap();
            assert_eq!(row.head, expected);
        };
        check(&mut wb, "L = {12.35, 0.12}");
        wb.set_option(Opt::Rounding, "10").unwrap(); // Five significant figures.
        check(&mut wb, "L = {12.346, 0.12346}");
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "rounding.ggb")
            .unwrap();
        check(&mut reopened, "L = {12.346, 0.12346}");
        assert!(wb.undo());
        check(&mut wb, "L = {12.35, 0.12}");
    }

    #[test]
    fn list_rounding_reaches_only_anonymous_dependent_texts() {
        use crate::options::Opt;
        use crate::workbench::Workbench;

        let xml = br#"<geogebra format="5.0">
            <kernel><decimals val="2"/></kernel>
            <construction>
                <element type="numeric" label="a"><value val="1.234567"/></element>
                <expression label="T" exp="&quot;n=&quot; + a"/>
                <element type="text" label="T"/>
                <expression label="L" exp="{&quot;n=&quot; + a, T, a, {&quot;n=&quot; + a}}"/>
                <element type="list" label="L"><decimals val="4"/></element>
                <expression label="M" exp="{&quot;n=&quot; + a}"/>
                <element type="list" label="M"><significantfigures val="3"/></element>
                <expression label="N" exp="{&quot;n=&quot; + a}"/>
                <element type="list" label="N"/>
            </construction>
        </geogebra>"#;
        let mut wb = Workbench::default();
        wb.load_bytes(xml, "rounding.ggb").unwrap();
        let show = |wb: &Workbench, label: &str| {
            let c = wb.construction();
            object_text(c, c.id(label).unwrap())
        };
        assert_eq!(
            show(&wb, "L"),
            r#"{"n=1.2346", "n=1.23", 1.23, {"n=1.2346"}}"#
        );
        let a = wb.construction().id("a").unwrap();
        assert!(wb.set_number(a, 12.34567));
        assert_eq!(
            show(&wb, "L"),
            r#"{"n=12.3457", "n=12.35", 12.35, {"n=12.3457"}}"#
        );
        assert_eq!(show(&wb, "M"), r#"{"n=12.3"}"#);
        assert_eq!(show(&wb, "N"), r#"{"n=12.35"}"#);
        wb.set_option(Opt::Rounding, "10").unwrap();
        assert_eq!(show(&wb, "N"), r#"{"n=12.346"}"#);
        assert_eq!(show(&wb, "M"), r#"{"n=12.3"}"#);

        // GeoList writes decimals only. Its figures setting does not survive reopening.
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "rounding.ggb")
            .unwrap();
        assert_eq!(show(&reopened, "M"), r#"{"n=12.346"}"#);
        let c = reopened.construction();
        assert!(c.appearance(c.id("M").unwrap()).input_rounding.is_none());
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
        assert_eq!(degrees(half), "30°0'0″");
        assert_eq!(degrees(33.69f64.to_radians()), "33°41'24″");
        assert_eq!(degrees(-1.0f64.to_radians()), "-1°0'0″");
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

    #[test]
    fn high_precision_does_not_add_digits_to_a_short_decimal() {
        let _format = in_format(Format {
            rounding: NumberRounding::Decimals(15),
            ..Format::default()
        });
        assert_eq!(n2(37.63), "37.63");
        assert_eq!(n2(3047.0400000000004), "3047.0400000000004");
        assert_eq!(n2(55.199999999999996), "55.199999999999996");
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
        assert_eq!(circle_equation(-0.001, 2.0, 1.0), "(x + 0)² + (y - 2)² = 1");
        assert_eq!(circle_equation(1e-9, 2.0, 1.0), "x² + (y - 2)² = 1");
        assert_eq!(
            value_text(&Value::Circle {
                cx: 5.55,
                cy: -6.49,
                r: 0.0
            }),
            "x² + y² - 11.1x + 12.98y = -72.92"
        );
    }

    #[test]
    fn rays_default_to_implicit_equations_and_limit_circles_show_their_matrix() {
        let c = geo_kernel::script::load(
            "A = (1, 2)\nB = (3, 5)\ng = Ray(A, B)\nk = Circle(A, 0)\n\
             L = Sequence(Ray(A, (3, 2 + i)), i, 1, 2)",
        )
        .unwrap();
        assert_eq!(object_text(&c, c.id("g").unwrap()), "-3x + 2y = 1");
        assert_eq!(
            object_text(&c, c.id("L").unwrap()),
            "{-x + 2y = 3, -x + y = 1}"
        );
        assert_eq!(
            object_text(&c, c.id("k").unwrap()),
            "x² + y² - 2x - 4y = -5"
        );
    }

    #[test]
    fn a_projective_intersection_at_infinity_has_question_mark_value() {
        let c = geo_kernel::script::load("g: y = 0\nh: y = 1\nP = Intersect(g, h)").unwrap();
        assert_eq!(object_text(&c, c.id("P").unwrap()), "?");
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
fn list_algebra_shows_the_bodies_of_imported_interval_functions() {
    let xml = br#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="3"/></element>
        <expression label="L" exp="{Function[a^2 - x^2, 0, a], Function[x^2, a, 5]}"/>
        <element type="list" label="L"/>
    </construction></geogebra>"#;
    let mut w = crate::workbench::Workbench::default();
    w.load_bytes(xml, "function intervals").unwrap();
    let c = w.construction();
    let a = c.id("a").unwrap();
    let list = c.id("L").unwrap();
    assert_eq!(object_text(c, list), "{3² - x², x²}");
    assert!(w.set_number(a, 2.0));
    assert_eq!(object_text(w.construction(), list), "{2² - x², x²}");
}

#[cfg(test)]
#[test]
fn list_algebra_keeps_latex_and_formats_several_hundred_members() {
    let latex = r"\frac{3}{2}";
    let literal = geo_kernel::script::text::literal(latex);
    let c = geo_kernel::script::load(&format!("L = {{{literal}, 1..400}}")).unwrap();
    let numbers = (1..=400)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    assert_eq!(
        object_text(&c, c.id("L").unwrap()),
        format!("{{\"{latex}\", {{{numbers}}}}}")
    );
}

#[cfg(test)]
#[test]
fn list_algebra_prints_the_whole_3999_element_sequence() {
    let c = geo_kernel::script::load("L = Sequence(0.01 n, n, 1, 3999)").unwrap();
    let id = c.id("L").unwrap();
    let expected = (1..=3999)
        .map(|n| {
            let fixed = format!("{}.{:02}", n / 100, n % 100);
            fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
        })
        .collect::<Vec<_>>()
        .join(", ");
    assert_eq!(object_text(&c, id), format!("{{{expected}}}"));
}

#[cfg(test)]
#[test]
fn nested_segment_sequences_show_all_lengths() {
    let c = geo_kernel::script::load(
        "lengths = Sequence(Sequence(Segment((0, 0), (i, j - j)), i, 1, 20), j, 1, 20)",
    )
    .unwrap();
    let row = format!(
        "{{{}}}",
        (1..=20)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert_eq!(
        object_text(&c, c.id("lengths").unwrap()),
        format!("{{{}}}", vec![row; 20].join(", "))
    );
}

#[cfg(test)]
#[test]
fn list_algebra_still_bounds_geometry_formatting() {
    let c = geo_kernel::script::load("L = Sequence((n, n), n, 1, 300)").unwrap();
    let id = c.id("L").unwrap();
    assert!(object_text(&c, id).ends_with("(256, 256), …}"));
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

#[cfg(test)]
#[test]
fn a_point_and_a_vector_print_in_their_coordinate_style() {
    use geo_kernel::algo::point::CoordMode;
    let mut c = geo_kernel::script::load("A = (1, 2)\nv = (3, 4)").unwrap();
    let (a, v) = (c.id("A").unwrap(), c.id("v").unwrap());
    for (mode, point, vector) in [
        (CoordMode::Polar, "(2.24; 63.43°)", "(5; 53.13°)"),
        (CoordMode::Complex, "1 + 2ί", "3 + 4ί"),
        (CoordMode::Cartesian, "(1, 2)", "(3, 4)"),
    ] {
        c.set_coordinate_style(a, mode).unwrap();
        c.set_coordinate_style(v, mode).unwrap();
        assert_eq!(object_text(&c, a), point, "{mode:?}");
        assert_eq!(object_text(&c, v), vector, "{mode:?}");
    }
}
