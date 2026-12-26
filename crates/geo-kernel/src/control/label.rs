// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/CaptionBuilder.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoAngle.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/view/algebra/GeoElementValueConverter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/util/ScientificFormatAdapter.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use crate::spreadsheet::Address;
use crate::{Construction, Id, Value};
use std::borrow::Cow;
use std::fmt::Write as _;
use std::sync::Arc;

const MAX_EXPANSION: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NumberRounding {
    Decimals(u32),
    SignificantFigures(u32),
}

impl Default for NumberRounding {
    fn default() -> Self {
        Self::Decimals(2)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SliderLabel {
    pub mode: i32,
    pub caption: Arc<str>,
}

/// Resolves the imported codes used by default object styles.
pub fn resolve_label_mode(mode: i32, default: i32) -> i32 {
    match mode {
        0..=3 | 9 => mode,
        4 => default,
        5..=8 => mode - 5,
        _ => 0,
    }
}

/// The graphics view accepts trailing spaces after the closing dollar.
pub fn latex_caption(caption: &str) -> Option<&str> {
    caption
        .strip_prefix('$')?
        .trim_end_matches(|ch| ch <= ' ')
        .strip_suffix('$')
}

impl Construction {
    /// The rounding of the document. The texts without a rounding of their
    /// own print with it, so they print again when it changes.
    pub fn set_number_rounding(&mut self, rounding: NumberRounding) {
        if self.number_rounding == rounding {
            return;
        }
        self.number_rounding = rounding;
        let texts: Vec<Id> = self
            .ids()
            .filter(|&id| matches!(self.kind(id), crate::Kind::Text | crate::Kind::List))
            .collect();
        for id in texts {
            self.refresh_text_rounding(id);
        }
    }

    /// The rounding of the document (`Kernel.setPrintDecimals`).
    pub fn number_rounding(&self) -> NumberRounding {
        self.number_rounding
    }

    pub fn set_slider_label(&mut self, id: Id, label: SliderLabel) {
        self.slider_labels.insert(id, label);
    }

    pub fn input_box_rounded_number(&self, id: Id, link: Id) -> Option<String> {
        let Value::Number(value) = self.value(link) else {
            return None;
        };
        let angle = self.kind(link) == crate::Kind::Angle;
        let symbolic = self.symbolic_mode(id);
        // `InputBoxRenderer.getTextForNumeric` prints the definition of any
        // other number.
        if !self.is_free_scalar(link)
            || (angle || symbolic) && self.construction_source(link).is_some()
        {
            return None;
        }
        // It uses the box's template, which defaults to the document
        // precision for independent numbers.
        let own = self.appearance(id).input_rounding;
        // shortcut: a number of at most 15 digits counts as typed, which the
        // symbolic editor shows in full; until the kernel keeps the source
        // of a typed decimal.
        if symbolic && own.is_none() && value.to_string().len() <= 17 {
            return None;
        }
        let rounding = own.or_else(|| {
            (!angle).then(|| {
                if symbolic {
                    self.number_rounding.for_editing()
                } else {
                    self.number_rounding
                }
            })
        })?;
        let mut text = String::new();
        rounding.write(&mut text, if angle { value.to_degrees() } else { value });
        if angle {
            text.push('°');
        }
        Some(text)
    }

    /// The digits of the kernel's scientific format (`Kernel.sf`): its
    /// significant figures, else the five it starts with.
    pub(crate) fn kernel_significant_figures(&self) -> u32 {
        match self.number_rounding {
            NumberRounding::SignificantFigures(figures) => figures.clamp(1, 15),
            NumberRounding::Decimals(_) => 5,
        }
    }

    pub fn format_display_number(&self, value: f64) -> String {
        let mut out = String::new();
        self.number_rounding.write(&mut out, value);
        out
    }

    pub fn slider_label(&self, id: Id, value: f64) -> Cow<'_, str> {
        let name = self.label(id);
        let saved = self.slider_labels.get(&id);
        let edited = self.appearance(id);
        let mode = edited
            .label_mode()
            .unwrap_or_else(|| saved.map_or(1, |label| label.mode));
        let caption = || {
            let text = edited
                .caption
                .as_deref()
                .or_else(|| saved.map(|label| label.caption.as_ref()));
            self.expand_caption(id, text.unwrap_or_default())
        };
        let prefix = match if mode == -1 {
            1
        } else {
            resolve_label_mode(mode, 1)
        } {
            1 => Cow::Borrowed(name),
            2 => {
                let mut out = String::new();
                self.write_label_value(&mut out, id, value);
                return Cow::Owned(out);
            }
            3 => return caption(),
            9 => caption(),
            _ => return Cow::Borrowed(name),
        };
        let mut out = match prefix {
            Cow::Borrowed(prefix) => {
                let mut out = String::with_capacity(prefix.len() + 24);
                out.push_str(prefix);
                out
            }
            Cow::Owned(prefix) => prefix,
        };
        out.push_str(" = ");
        self.write_label_value(&mut out, id, value);
        Cow::Owned(out)
    }

    /// The value shown in a slider label or a caption: an angle in degrees
    /// (`GeoAngle.toValueString`).
    fn write_label_value(&self, out: &mut String, id: Id, value: f64) {
        if self.kind(id) == crate::Kind::Angle {
            self.number_rounding.write(out, value.to_degrees());
            out.push('°');
        } else if let Some(exact) = self.symbolic_display_string(id) {
            out.push_str(&exact);
        } else {
            self.number_rounding.write(out, value);
        }
    }

    pub fn checkbox_caption(&self, id: Id) -> Cow<'_, str> {
        self.object_caption(id)
    }

    pub fn object_caption(&self, id: Id) -> Cow<'_, str> {
        let caption = self
            .appearance(id)
            .caption
            .as_deref()
            .or_else(|| self.control(id).map(|control| control.caption.as_str()))
            .unwrap_or_default();
        self.expand_caption(id, caption)
    }

    pub fn next_cell_tooltip(&self, id: Id) -> Option<Cow<'_, str>> {
        let (address, cell) = self.next_cell(id)?;
        self.adjacent_value(address, cell)
    }

    fn next_cell(&self, id: Id) -> Option<(Address, Id)> {
        let address = Address::parse(self.label(id))?;
        let next = Address::new(address.column + 1, address.row)?;
        Some((next, self.spreadsheet_cell(next)?))
    }

    /// CaptionBuilder and the next-cell tooltip both use toValueString
    /// of the cell immediately to the right, with the document rounding.
    fn adjacent_value(&self, address: Address, cell: Id) -> Option<Cow<'_, str>> {
        let value = crate::expr::with_evaluation_budget(MAX_EXPANSION as u64, || {
            Some(match self.value(cell) {
                Value::Text => Cow::Borrowed(self.text(cell).unwrap_or_default()),
                Value::Button => Cow::Borrowed(""),
                Value::InputBox => self.input_box_value_text(cell),
                Value::Image => Cow::Borrowed(self.label(cell)),
                Value::PieChart => Cow::Borrowed("PieChart"),
                Value::PenStroke { .. } => {
                    let stroke = self.stroke(cell)?;
                    // Even the shortest break occupies ten bytes with its comma.
                    if stroke.points.len() > MAX_EXPANSION / 10 {
                        return None;
                    }
                    Cow::Owned(format!(
                        "PenStrokeBezier[{}]",
                        crate::algo::stroke::saved_coords(stroke)
                    ))
                }
                Value::List { .. }
                | Value::Function
                | Value::FunctionNVar
                | Value::Curve { .. }
                | Value::Locus { .. } => Cow::Owned(self.caption_object_value(cell)?),
                Value::Line { .. }
                | Value::Ray { .. }
                | Value::Circle { .. }
                | Value::Conic { .. }
                | Value::ImplicitCurve => Cow::Owned(self.displayed_equation(cell)?),
                _ => Cow::Owned(self.spreadsheet_display(address)),
            })
        })?;
        (value.len() <= MAX_EXPANSION).then_some(value)
    }

    /// Expands the saved caption's substitutions and falls back to the object name.
    pub fn expand_caption<'a>(&'a self, id: Id, caption: &'a str) -> Cow<'a, str> {
        // Bound the text handed to the renderer. Caption substitutions can
        // repeat long object values, so fall back to the literal on overflow.
        let name = self.label(id);
        if caption.is_empty() {
            return Cow::Borrowed(name);
        }
        if caption.len() > MAX_EXPANSION {
            return Cow::Borrowed(&caption[..caption.floor_char_boundary(MAX_EXPANSION)]);
        }
        if !caption.contains('%') {
            return Cow::Borrowed(caption);
        }
        let mut out = String::with_capacity(caption.len());
        let mut rest = caption;
        // Resolve repeated %v and %c substitutions only once per caption.
        let mut shown = None;
        let mut next = None;
        while let Some((literal, suffix)) = rest.split_once('%') {
            out.push_str(literal);
            let Some(code) = suffix.chars().next() else {
                rest = "%";
                break;
            };
            rest = &suffix[code.len_utf8()..];
            let value = match code {
                'n' => Cow::Borrowed(name),
                'v' => {
                    let display: &str = shown.get_or_insert_with(|| match self.value(id) {
                        Value::Number(value) => {
                            let mut text = String::new();
                            self.write_label_value(&mut text, id, value);
                            Cow::Owned(text)
                        }
                        _ => self.caption_value(id),
                    });
                    Cow::Borrowed(display)
                }
                'f' | 'd' => self.caption_value(id),
                'c' => {
                    let cell = next.get_or_insert_with(|| match self.next_cell(id) {
                        Some((address, cell)) => self.adjacent_value(address, cell),
                        None => Some(Cow::Borrowed("")),
                    });
                    let Some(text) = cell.as_deref() else {
                        return Cow::Borrowed(caption);
                    };
                    Cow::Borrowed(text)
                }
                _ => {
                    out.push('%');
                    out.push(code);
                    continue;
                }
            };
            if out.len() + value.len() > MAX_EXPANSION {
                return Cow::Borrowed(caption);
            }
            out.push_str(&value);
        }
        if out.len() + rest.len() > MAX_EXPANSION {
            return Cow::Borrowed(caption);
        }
        out.push_str(rest);
        if out.is_empty() {
            Cow::Borrowed(name)
        } else {
            Cow::Owned(out)
        }
    }

    fn caption_value(&self, id: Id) -> Cow<'_, str> {
        match self.value(id) {
            Value::Number(value) => Cow::Owned(self.format_display_number(value)),
            Value::Bool(true) => Cow::Borrowed("true"),
            Value::Bool(false) => Cow::Borrowed("false"),
            Value::Text => Cow::Borrowed(self.text(id).unwrap_or_default()),
            Value::Undefined => Cow::Borrowed("?"),
            _ => Cow::Borrowed(self.label(id)),
        }
    }
}

impl NumberRounding {
    /// The edit template: five digits at least (`StringTemplate.editTemplate`).
    pub fn for_editing(self) -> Self {
        match self {
            Self::Decimals(places) => Self::Decimals(places.max(5)),
            Self::SignificantFigures(figures) => Self::SignificantFigures(figures.max(5)),
        }
    }

    /// `value` as text. A number that is not finite is its symbol.
    pub fn text(self, value: f64) -> String {
        let mut out = String::new();
        self.write(&mut out, value);
        out
    }

    fn write(self, out: &mut String, value: f64) {
        self.write_in_width(out, value, 16);
    }

    /// `value` as a `ScientificFormat` of `max_width` prints it with
    /// significant figures: 16 for the kernel's, 20 for a text's template.
    pub(crate) fn write_in_width(self, out: &mut String, value: f64, max_width: i32) {
        match value {
            _ if value.is_nan() => out.push('?'),
            f64::INFINITY => out.push('∞'),
            f64::NEG_INFINITY => out.push_str("-∞"),
            std::f64::consts::PI => out.push('π'),
            _ => match self {
                Self::Decimals(_) if value.abs() >= (1u64 << 53) as f64 => {
                    write_scientific(out, &format!("{value:.14e}"), true);
                }
                Self::Decimals(places) => write_decimal(out, value, places.min(15)),
                Self::SignificantFigures(figures) => {
                    let digits = figures.clamp(1, 15);
                    let precision = (digits - 1) as usize;
                    let value = value + 0.0;
                    let mut scientific = format!("{value:.precision$e}");
                    let mut position = decimal_position(&scientific);
                    if is_decimal_midpoint(value.abs(), digits as i32 - position) {
                        // Rust formats exact ties to even. The reference rounds
                        // them away from zero, so move just that tie by one ulp.
                        let above = value.abs().next_up().copysign(value);
                        scientific = format!("{above:.precision$e}");
                        position = decimal_position(&scientific);
                    }
                    if !(digits as i32 + 1 - max_width..=max_width).contains(&position) {
                        write_scientific(out, &scientific, false);
                        return;
                    }
                    let (mantissa, _) = scientific.split_once('e').unwrap();
                    let (sign, mantissa) = mantissa
                        .strip_prefix('-')
                        .map_or(("", mantissa), |m| ("-", m));
                    out.push_str(sign);
                    if position <= 0 {
                        out.push_str("0.");
                        out.extend(std::iter::repeat_n('0', (-position) as usize));
                    }
                    for (i, digit) in mantissa.chars().filter(|&ch| ch != '.').enumerate() {
                        if i != 0 && i as i32 == position {
                            out.push('.');
                        }
                        out.push(digit);
                    }
                    out.extend(std::iter::repeat_n(
                        '0',
                        position.saturating_sub(digits as i32).max(0) as usize,
                    ));
                }
            },
        }
    }
}

fn decimal_position(scientific: &str) -> i32 {
    scientific
        .split_once('e')
        .unwrap()
        .1
        .parse::<i32>()
        .unwrap()
        + 1
}

fn is_decimal_midpoint(value: f64, places: i32) -> bool {
    match places {
        // Powers of ten through 22 are exact doubles. Beyond 22 the
        // midpoint's factor of 5 alone needs more than 53 bits.
        0..=22 => {
            let scale = 10_u128.pow(places as u32) as f64;
            let scaled = value * scale;
            scaled.fract() == 0.5 && value.mul_add(scale, -scaled) == 0.0
        }
        -22..=-1 => {
            let scale = 10_u128.pow(places.unsigned_abs()) as f64;
            value % scale == scale / 2.0
        }
        _ => false,
    }
}

/// DecimalFormat's half-up rule for a binary value. The fused difference
/// disambiguates a product that rounded to a half during scaling.
pub(crate) fn write_decimal(out: &mut String, value: f64, places: u32) {
    let scale = 10_u64.pow(places);
    let absolute = value.abs();
    // DecimalFormat keeps the shortest decimal when all its digits fit.
    // Past this point, scaling the binary fraction can invent extra digits.
    if (absolute.next_up() - absolute) * scale as f64 > 1.0 {
        let _ = write!(out, "{value}");
        return;
    }
    let fraction = absolute.fract();
    let scaled = fraction * scale as f64;
    let rounded = if scaled.fract() == 0.5 && fraction.mul_add(scale as f64, -scaled) < 0.0 {
        scaled.floor()
    } else {
        scaled.round()
    } as u64;
    let whole = absolute as u64 + rounded / scale;
    let mut fractional = rounded % scale;
    if value.is_sign_negative() && (whole != 0 || fractional != 0) {
        out.push('-');
    }
    let _ = write!(out, "{whole}");
    if fractional != 0 {
        let mut digits = places as usize;
        while fractional.is_multiple_of(10) {
            fractional /= 10;
            digits -= 1;
        }
        let _ = write!(out, ".{fractional:0digits$}");
    }
}

fn write_scientific(out: &mut String, scientific: &str, trim_zeros: bool) {
    const SUPERSCRIPT: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let (mantissa, exponent) = scientific.split_once('e').unwrap();
    out.push_str(if trim_zeros {
        mantissa.trim_end_matches('0').trim_end_matches('.')
    } else {
        mantissa
    });
    out.push_str(" ⋅ 10");
    out.extend(exponent.bytes().map(|digit| {
        if digit == b'-' {
            '⁻'
        } else {
            SUPERSCRIPT[usize::from(digit - b'0')]
        }
    }));
}

#[cfg(test)]
mod tests {
    use crate::kernel::control::encode_text;
    use crate::script;

    #[test]
    fn checkbox_caption_uses_the_value_in_the_same_row_of_the_next_column() {
        let pattern = encode_text("%n|%v|%d|%f|%c");
        for (rhs, expected) in [
            ("(1/3, 5)", "(0.33, 5)"),
            (r#"{1/3, (2,4), "hi"}"#, r#"{0.33, (2, 4), "hi"}"#),
            ("Segment((0,0),(1,1))", "1.41"),
            ("90°", "90°"),
            ("Vector((1,2))", "(1, 2)"),
            ("Line((1,1), (2,3))", "-2x + y = -1"),
            ("x^2 + 1", "x² + 1"),
            (r#""text""#, "text"),
            ("Circle((2,3),4)", "(x - 2)² + (y - 3)² = 16"),
            ("Polygon((0,0),(1,0),(1,1))", "0.5"),
            ("{{1,2},{3,4}}", "{{1, 2}, {3, 4}}"),
            ("PieChart({1,2})", "PieChart"),
            (r#"Button("Click")"#, ""),
            ("$inputBox(B1, _)", "7"),
            ("Ray((1,1),(3,2))", "-x + 2y = 1"),
            ("0/0", "?"),
            ("PolyLine((0,0),(2,0),(2,1))", "3"),
            ("Curve(t,t^2,t,0,1)", "(t, t²)"),
            ("{Segment((0,0),(1,1)),90°}", "{1.41, 90°}"),
            (
                "PenStroke(1,1,2,2)",
                "PenStrokeBezier[1.0000E0,1.0000E0,1,2.0000E0,2.0000E0,0,NaN,NaN,0]",
            ),
        ] {
            let c = script::load(&format!(
                "A2 = $checkBox(true, {pattern})\nB1 = 7\nB2 = {rhs}"
            ))
            .unwrap();
            let id = c.id("A2").unwrap();
            assert_eq!(
                c.checkbox_caption(id),
                format!("A2|true|true|true|{expected}"),
                "{rhs}"
            );
            assert_eq!(c.next_cell_tooltip(id).as_deref(), Some(expected));
        }
    }

    #[test]
    fn checkbox_caption_follows_edits_across_a_column_rollover_and_bounds_large_lists() {
        let pattern = encode_text("item %c / %c");
        let mut c = script::load(&format!(
            "Z3 = $checkBox(true, {pattern})\nn = 2\nAA3 = (n, n+1)"
        ))
        .unwrap();
        let id = c.id("Z3").unwrap();
        assert_eq!(c.checkbox_caption(id), "item (2, 3) / (2, 3)");
        c.set_number(c.id("n").unwrap(), 4.0).unwrap();
        assert_eq!(c.checkbox_caption(id), "item (4, 5) / (4, 5)");
        let c = script::load(&format!(
            "A1 = $checkBox(true, {pattern})\nB1 = Sequence(20000)"
        ))
        .unwrap();
        assert_eq!(c.checkbox_caption(c.id("A1").unwrap()), "item %c / %c");
    }
}
