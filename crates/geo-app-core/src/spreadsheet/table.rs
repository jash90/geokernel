// Follows GeoGebra's EUPL 1.2 DataImport, CSVParser and RelativeCopy.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! Tables in plain text: what the clipboard or a file gives the sheet.

use super::BlockError;

/// The longest text read as a table, in bytes.
pub const MAX_TABLE_BYTES: usize = 1 << 20;
/// The cells a table may have before the limits of the sheet apply.
const MAX_TABLE_CELLS: usize = 1 << 16;

/// Reads tab or comma separated text. Rows have the same length.
pub fn parse_table(text: &str) -> Result<Vec<Vec<String>>, BlockError> {
    if text.len() > MAX_TABLE_BYTES {
        return Err(BlockError::TooLarge);
    }
    let separator = if text.contains('\t') { '\t' } else { ',' };
    let mut lines: Vec<&str> = split_lines(text);
    if lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let mut parser = Parser {
        separator,
        in_field: false,
        pending: None,
    };
    let mut rows: Vec<Vec<String>> = lines.iter().map(|line| parser.line(line)).collect();
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 {
        return Err(BlockError::Table);
    }
    if width.saturating_mul(rows.len()) > MAX_TABLE_CELLS {
        return Err(BlockError::TooLarge);
    }
    for row in &mut rows {
        for value in &mut *row {
            *value = plain_number(value);
        }
        row.resize(width, String::new());
    }
    Ok(rows)
}

/// Splits at `\r\n`, `\n` and `\r`.
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        lines.push(&rest[..at]);
        rest = &rest[at..];
        rest = rest.strip_prefix("\r\n").unwrap_or_else(|| &rest[1..]);
    }
    lines.push(rest);
    lines
}

struct Parser {
    separator: char,
    in_field: bool,
    /// A quoted field that goes on in the next line.
    pending: Option<String>,
}

impl Parser {
    fn line(&mut self, line: &str) -> Vec<String> {
        let chars: Vec<char> = line.chars().collect();
        let mut fields = Vec::new();
        let mut field = String::new();
        let mut quoted = false;
        if let Some(pending) = self.pending.take() {
            field = pending;
            quoted = true;
        }
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            let next = chars.get(i + 1).copied();
            let inside = quoted || self.in_field;
            if ch == '\\' {
                if let Some(next) = next.filter(|&c| inside && (c == '"' || c == '\\')) {
                    field.push(next);
                    i += 1;
                }
            } else if ch == '"' {
                if inside && next == Some('"') {
                    field.push('"');
                    i += 1;
                } else {
                    quoted = !quoted;
                    let embedded = i > 2
                        && chars[i - 1] != self.separator
                        && next.is_some_and(|c| c != self.separator);
                    if embedded {
                        if !field.is_empty() && field.chars().all(char::is_whitespace) {
                            field.clear();
                        } else {
                            field.push('"');
                        }
                    }
                }
                self.in_field = !self.in_field;
            } else if ch == self.separator && !quoted {
                fields.push(std::mem::take(&mut field));
                self.in_field = false;
            } else {
                field.push(ch);
                self.in_field = true;
            }
            i += 1;
        }
        if quoted {
            field.push('\n');
            self.pending = Some(field);
        } else {
            fields.push(field);
        }
        fields
    }
}

/// A number with grouped digits or a decimal comma as a plain number.
fn plain_number(value: &str) -> String {
    let plain = if is_grouped(value) {
        value.replace(',', "")
    } else {
        value.replace(',', ".")
    };
    if is_number(&plain) {
        plain
    } else {
        value.to_owned()
    }
}

/// `^-?\d?\d?\d,(\d\d\d,)*\d\d\d$`
fn is_grouped(value: &str) -> bool {
    let mut groups = value.strip_prefix('-').unwrap_or(value).split(',');
    let digits = |group: &str| group.bytes().all(|b| b.is_ascii_digit());
    groups
        .next()
        .is_some_and(|first| (1..=3).contains(&first.len()) && digits(first))
        && {
            let rest: Vec<&str> = groups.collect();
            !rest.is_empty() && rest.iter().all(|group| group.len() == 3 && digits(group))
        }
}

/// `RelativeCopy.isNumber`: text a cell takes as a number without `=`.
pub(super) fn is_number(text: &str) -> bool {
    let text = text.trim();
    let text = text.strip_suffix(['°', '%']).unwrap_or(text);
    // Java's `split` drops empty parts at the end.
    let mut parts: Vec<&str> = text.split('E').collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    matches!(parts.len(), 1 | 2) && parts.iter().all(|part| is_standard_number(part))
}

fn is_standard_number(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_digit() || matches!(first, '.' | '-' | '+' | '\u{2212}')) {
        return false;
    }
    let mut points = 0;
    chars.all(|ch| {
        if ch == '.' {
            points += 1;
        }
        ch.is_ascii_digit() || (ch == '.' && points == 1)
    })
}

/// The source of a number `is_number` accepts, if it has a value.
pub(super) fn number_source(text: &str) -> Option<String> {
    let text = text.trim().replace('\u{2212}', "-");
    if !is_number(&text) {
        return None;
    }
    let (body, unit) = match text.strip_suffix(['°', '%']) {
        Some(body) => (body, &text[body.len()..]),
        None => (text.as_str(), ""),
    };
    let body = body.strip_prefix('+').unwrap_or(body);
    let value: f64 = body.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    // Digits without an exponent stay as they are written.
    let literal = if body.contains('E') {
        geo_kernel::spreadsheet::literal(value)
    } else {
        body.to_owned()
    };
    Some(format!("{literal}{unit}"))
}

/// A number as the clipboard holds it: 15 digits, as
/// `StringTemplate.maxPrecision` writes them.
pub(super) fn precise(value: f64) -> String {
    if !value.is_finite() {
        return "?".into();
    }
    if value == 0.0 {
        return "0".into();
    }
    let scientific = format!("{value:.14e}");
    let (_, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if (-5..15).contains(&exponent) {
        format!("{value:.*}", (14 - exponent).max(0) as usize)
    } else {
        scientific.replace('e', "E")
    }
}

/// `CopyPasteCut.removeTrailingZeros` trims the entire value string when it
/// contains a decimal point, including text and scientific notation.
pub(super) fn trimmed(value: &str) -> &str {
    let Some(point) = value.find('.') else {
        return value;
    };
    let without_zeros = value.trim_end_matches('0');
    if without_zeros.len() == point + 1 {
        &without_zeros[..point]
    } else {
        without_zeros
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Vec<String>> {
        parse_table(text).unwrap()
    }

    #[test]
    fn separators_quotes_and_line_ends() {
        assert_eq!(
            rows("1,2\r\n3,4\r5,6\n"),
            [["1", "2"], ["3", "4"], ["5", "6"]]
        );
        assert_eq!(rows("a\tb,c"), [["a", "b,c"]]);
        assert_eq!(rows("1;2"), [["1;2"]]);
        assert_eq!(rows("\"a,b\",c"), [["a,b", "c"]]);
        assert_eq!(rows("\"x\ny\",3"), [["", ""], ["x\ny", "3"]]);
        assert_eq!(rows("1\t2\n3"), [["1", "2"], ["3", ""]]);
        assert_eq!(parse_table(""), Err(BlockError::Table));
        let wide = format!("{}\n{}", ",".repeat(1 << 18), "\n".repeat(1 << 18));
        assert_eq!(parse_table(&wide), Err(BlockError::TooLarge));
        let long = "x".repeat(MAX_TABLE_BYTES + 1);
        assert_eq!(parse_table(&long), Err(BlockError::TooLarge));
        assert_eq!(rows("\n"), [[""]]);
    }

    #[test]
    fn decimal_commas_and_grouped_digits() {
        assert_eq!(
            rows("0,5\t1,234\t-12,345,678\t1234,5\t1,2,3"),
            [["0.5", "1234", "-12345678", "1234.5", "1,2,3"]]
        );
        assert!(is_number("1E3") && is_number("−4") && is_number("20%") && is_number(".5"));
        assert!(!is_number("1e3") && !is_number("1.2.3") && !is_number("x") && !is_number(""));
        assert_eq!(number_source("+3").as_deref(), Some("3"));
        assert_eq!(number_source("1E3").as_deref(), Some("1000"));
        assert_eq!(number_source("-").as_deref(), None);
    }

    #[test]
    fn numbers_of_the_clipboard() {
        for (value, text) in [
            (1.0 / 3.0, "0.333333333333333"),
            (2.5, "2.5"),
            (10.0, "10"),
            (-100.25, "-100.25"),
            (1e20, "1.00000000000000E2"),
        ] {
            assert_eq!(trimmed(&precise(value)), text);
        }
    }
}
