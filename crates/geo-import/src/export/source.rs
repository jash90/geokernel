//! The sources of the journal as a file has them.

use geo_kernel::{script, Construction, Kind};
use std::borrow::Cow;

/// `source` with the characters of its texts as they are (`MyStringBuffer`):
/// only the journal escapes them. A text with a quote is a sum, in brackets
/// inside a larger expression.
pub(crate) fn literal_texts(source: &str) -> Cow<'_, str> {
    if !source.contains('\\') {
        return source.into();
    }
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(quote) = rest.find('"') {
        out.push_str(&rest[..quote]);
        let Some((text, after)) = decoded_text(&rest[quote + 1..]) else {
            break;
        };
        let parts: Vec<_> = text.split('"').map(|part| format!("\"{part}\"")).collect();
        let sum = parts.join(" + UnicodeToLetter(34) + ");
        if parts.len() > 1 && !(out.is_empty() && after.is_empty()) {
            out.extend(["(", &sum, ")"]);
        } else {
            out.push_str(&sum);
        }
        rest = after;
    }
    out.push_str(rest);
    out.into()
}

/// The contents of a text after its first quote, and what follows the last.
fn decoded_text(source: &str) -> Option<(String, &str)> {
    let mut text = String::new();
    let mut rest = source;
    loop {
        let at = rest.find(['"', '\\'])?;
        text.push_str(&rest[..at]);
        let escapes = [
            (r"\\", '\\'),
            (r#"\""#, '"'),
            (r"\u{a}", '\n'),
            (r"\u{d}", '\r'),
            (r"\", '\\'),
        ];
        rest = &rest[at..];
        let Some((after, ch)) = escapes
            .iter()
            .find_map(|&(escape, ch)| Some((rest.strip_prefix(escape)?, ch)))
        else {
            return Some((text, &rest[1..]));
        };
        text.push(ch);
        rest = after;
    }
}

/// `Function(f, a, b)` and `Function(f, t, a, b)` as the condition that they
/// make (`CmdFunction`), after the name of its variable. `None` for another
/// source and for a variable that is no name.
pub(super) fn interval_condition<'a>(
    c: &Construction,
    source: &'a str,
) -> Option<(&'a str, String)> {
    let Some(("Function", args)) = script::split_call(source.trim()) else {
        return None;
    };
    let (function, variable, from, to) = match *args {
        [function, from, to] => (function, "x", from, to),
        [function, variable, from, to] => (function, variable, from, to),
        _ => return None,
    };
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    if !variable.starts_with(char::is_alphabetic) || !variable.chars().all(word) {
        return None;
    }
    let named = |id| c.kind(id) == Kind::Function;
    let value = if c.id(function).is_some_and(named) {
        format!("{function}({variable})")
    } else {
        function.to_owned()
    };
    let bound = |bound: &str| match c.id(bound).is_some() || bound.parse::<f64>().is_ok() {
        true => bound.to_owned(),
        false => format!("({bound})"),
    };
    let (from, to) = (bound(from), bound(to));
    let condition = format!("If({from} ≤ {variable} ≤ {to}, {value})");
    Some((variable, condition))
}

/// The condition of an argument or a list member. One with another variable
/// than `x` could not be read again.
pub(super) fn argument_condition(c: &Construction, source: &str) -> Option<String> {
    let (variable, condition) = interval_condition(c, source)?;
    (variable == "x").then_some(condition)
}

#[cfg(test)]
mod tests {
    use super::literal_texts;

    #[test]
    fn texts_lose_the_escapes_of_a_script_line() {
        for (journal, file) in [
            (r#""a\\b" + n"#, r#""a\b" + n"#),
            (r#""\frac{" + n"#, r#""\frac{" + n"#),
            (
                r#"{"\\", "\u{a}", "\u{b}"}"#,
                "{\"\\\", \"\n\", \"\\u{b}\"}",
            ),
            (r#""\"""#, r#""" + UnicodeToLetter(34) + """#),
            (
                r#"Length("c\"d") \ 2"#,
                r#"Length(("c" + UnicodeToLetter(34) + "d")) \ 2"#,
            ),
            (r#"{1, 2} \ {2}"#, r#"{1, 2} \ {2}"#),
        ] {
            assert_eq!(literal_texts(journal), file);
        }
    }
}
