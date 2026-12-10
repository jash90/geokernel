// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/util/ScientificFormatAdapter.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Numbers in a text with a rounding of its own (`GeoText.setPrintDecimals`,
//! `setPrintFigures`): the template `StringTemplate.printDecimals` or
//! `printFigures` of the text; or with the rounding of the document, the
//! kernel's own formats (`StringTemplate.defaultTemplate`).

use crate::expr::decimal::Dec;
use crate::kernel::control::NumberRounding;
use crate::kernel::text::TextRounding;

/// The width of `StringTemplate.printFigures`' scientific format.
const TEMPLATE_WIDTH: i32 = 20;
/// The width of the kernel's scientific format (`Kernel.sf`).
const KERNEL_WIDTH: i32 = 16;

/// `Kernel.format(double, tpl)`.
pub(super) fn number(value: f64, latex: bool, text: TextRounding) -> String {
    let rounding = text.rounding;
    if !value.is_finite()
        || value == std::f64::consts::PI
        || matches!(rounding, NumberRounding::Decimals(_)) && value.abs() >= (1u64 << 53) as f64
    {
        return super::format_number_with_template(value, latex);
    }
    let width = if text.own {
        TEMPLATE_WIDTH
    } else {
        KERNEL_WIDTH
    };
    let mut out = String::new();
    rounding.write_in_width(&mut out, value, width);
    out
}

/// `Kernel.format(BigDecimal, tpl)` of a number with the exact decimal
/// `exact`; `kernel_figures` is the digit count of the kernel's own
/// scientific format, which prints a scaled decimal in powers of ten.
pub(super) fn exact(
    exact: &Dec,
    value: f64,
    latex: bool,
    text: TextRounding,
    kernel_figures: u32,
) -> String {
    let rounding = text.rounding;
    if value == 0.0 || !value.is_finite() || value == std::f64::consts::PI {
        return number(value, latex, text);
    }
    match rounding {
        NumberRounding::Decimals(places) => {
            if value.abs() >= (1u64 << 53) as f64 {
                return number(value, latex, text);
            }
            exact
                .set_scale_half_up(i64::from(places.min(15)))
                .map_or_else(|| number(value, latex, text), |scaled| plain(&scaled))
        }
        NumberRounding::SignificantFigures(figures) => {
            let log = value.abs().log10();
            if log == log.trunc() {
                return number(value, latex, text);
            }
            let figures = i64::from(figures.clamp(1, 15));
            let floor = log.floor() as i64;
            let scale = (figures - 1 - floor).min(16 - floor);
            exact
                .set_scale_half_up(scale)
                .and_then(|scaled| {
                    let string = scientific_string(&scaled, scale);
                    if string.contains('E') {
                        pretty_print(&string, kernel_figures as i32)
                    } else {
                        Some(strip_extra_zeros(string, figures as usize))
                    }
                })
                .unwrap_or_else(|| number(value, latex, text))
        }
    }
}

/// `BigDecimal.toPlainString` after `stripTrailingZeros`.
fn plain(value: &Dec) -> String {
    let (negative, digits, exp) = value.parts();
    if digits.is_empty() {
        return "0".into();
    }
    let mut out = String::from(if negative { "-" } else { "" });
    let digit = |d: &u8| char::from(b'0' + d);
    if exp >= 0 {
        out.extend(digits.iter().map(digit));
        out.extend(std::iter::repeat_n('0', exp as usize));
    } else {
        let fraction = exp.unsigned_abs() as usize;
        if digits.len() > fraction {
            let (whole, rest) = digits.split_at(digits.len() - fraction);
            out.extend(whole.iter().map(digit));
            out.push('.');
            out.extend(rest.iter().map(digit));
        } else {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', fraction - digits.len()));
            out.extend(digits.iter().map(digit));
        }
    }
    out
}

/// `BigDecimal.toString` of `value` at the scale `scale`, which keeps every
/// digit of `value`.
fn scientific_string(value: &Dec, scale: i64) -> String {
    let (negative, mut digits, exp) = value.parts();
    if digits.is_empty() {
        digits.push(0);
    } else {
        digits.extend(std::iter::repeat_n(0, (exp + scale).max(0) as usize));
    }
    let unscaled: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
    let mut out = String::from(if negative { "-" } else { "" });
    if scale == 0 {
        out.push_str(&unscaled);
        return out;
    }
    let adjusted = unscaled.len() as i64 - 1 - scale;
    if scale > 0 && adjusted >= -6 {
        let fraction = scale as usize;
        if unscaled.len() > fraction {
            let (whole, rest) = unscaled.split_at(unscaled.len() - fraction);
            out.push_str(whole);
            out.push('.');
            out.push_str(rest);
        } else {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', fraction - unscaled.len()));
            out.push_str(&unscaled);
        }
        return out;
    }
    out.push_str(&unscaled[..1]);
    if unscaled.len() > 1 {
        out.push('.');
        out.push_str(&unscaled[1..]);
    }
    out.push('E');
    if adjusted >= 0 {
        out.push('+');
    }
    out.push_str(&adjusted.to_string());
    out
}

/// `Kernel.stripExtraZeros` of a plain decimal.
fn strip_extra_zeros(mut text: String, figures: usize) -> String {
    let bytes = text.as_bytes();
    let period = text.find('.').map_or(-1, |i| i as i64);
    let first = bytes
        .iter()
        .position(|b| (b'1'..=b'9').contains(b))
        .map_or(-2, |i| i as i64);
    let integer = bytes[(period + 1) as usize..].iter().all(|&b| b == b'0');
    let after = if period > first {
        first + figures as i64 + 1
    } else {
        first + figures as i64
    };
    let after = if integer { period } else { period.max(after) };
    if (0..text.len() as i64).contains(&after) {
        text.truncate(after as usize);
    }
    text
}

/// `ScientificFormatAdapter.prettyPrint` of the kernel's format; `None`
/// where the reference throws.
fn pretty_print(text: &str, figures: i32) -> Option<String> {
    let e = text.find('E')?;
    let exponent = text[e + 1..].parse::<i32>().ok()? + 1;
    if exponent > KERNEL_WIDTH || exponent < -KERNEL_WIDTH + figures + 1 {
        return Some(text.to_owned());
    }
    let sign = usize::from(text.starts_with('-'));
    let mut result = String::new();
    result.push_str(text.get(sign..sign + 1)?);
    result.push_str(text.get(sign + 2..e)?);
    if exponent >= figures {
        result.extend(std::iter::repeat_n('0', (exponent - figures) as usize));
    } else if exponent <= 0 {
        result.insert_str(0, "0.");
        result.insert_str(2, &"0".repeat(exponent.unsigned_abs() as usize));
    } else {
        let at = exponent as usize;
        if at > result.len() {
            return None;
        }
        result.insert(at, '.');
    }
    if sign > 0 {
        result.insert(0, '-');
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(rounding: NumberRounding) -> TextRounding {
        TextRounding {
            rounding,
            own: true,
        }
    }

    fn dec(text: &str) -> Dec {
        Dec::parse(text).unwrap()
    }

    fn figures(text: &str, digits: u32) -> String {
        let value: f64 = text.parse().unwrap();
        exact(
            &dec(text),
            value,
            false,
            own(NumberRounding::SignificantFigures(digits)),
            5,
        )
    }

    #[test]
    fn a_scaled_decimal_prints_as_the_reference_template_does() {
        // trailing zeros up to the figures
        assert_eq!(figures("2.5", 3), "2.50");
        assert_eq!(figures("-0.004", 3), "-0.00400");
        // a power of ten of the scaled decimal takes the kernel's five figures
        assert_eq!(figures("12345.678", 3), "123");
        assert_eq!(figures("123456789", 3), "1230000");
        // an integer keeps no fraction
        assert_eq!(figures("1234", 5), "1234");
        let places = |text: &str, n| {
            exact(
                &dec(text),
                text.parse().unwrap(),
                false,
                own(NumberRounding::Decimals(n)),
                5,
            )
        };
        assert_eq!(places("0.125", 2), "0.13");
        assert_eq!(places("12345.678", 15), "12345.678");
        assert_eq!(places("2.5", 0), "3");
        assert_eq!(places("-0.004", 2), "0");
    }
}
