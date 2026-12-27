//! Undefined `t`, `x`, `y` and `z` as function variables
//! (`VariableReplacerAlgorithm.replaceToken`, `FunctionVarCollector`).
//!
//! A name that is no object splits into objects, `pi`, `e`, `i`, digits and
//! the one-letter variables `t`, `x`, `y`, `z` (`text` is `t e x t`). An
//! expression whose only unknowns are such variables is a function of them,
//! in alphabetical order (`TreeSet`). A function of `y` or of `z` alone is
//! refused ("Please enter an explicit function in y"), and so is one of `x`
//! alone, which the parser already reads.

use crate::kernel::{Construction, Id};

const VARIABLES: [&str; 4] = ["t", "x", "y", "z"];
const MAX_WORD: usize = 64;

/// A whole Sum command collects the variables of its summand before
/// the heading of the assignment is applied. The index is local, and
/// an unused formal does not occur in the resulting signature.
pub(super) fn function_sum(
    c: &mut Construction,
    label: &str,
    rhs: &str,
    formals: &[&str],
) -> Option<Id> {
    let ("Sum", args) = super::split_call(rhs)? else {
        return None;
    };
    let [body, index, _, _] = args.as_slice() else {
        return None;
    };
    let mut names = crate::bound::Bound::of_saved_text(body, false)
        .free_tokens()
        .filter(|name| {
            name != index
                && (VARIABLES.contains(name) || formals.contains(name))
                && c.id(name).is_none()
        })
        .collect::<Vec<_>>();
    names.sort_unstable();
    names.dedup();
    if names.len() < 2 {
        return None;
    }
    let start = c.checkpoint();
    if let Ok(id) = crate::expr::define_system_function(c, label, rhs, &names) {
        return Some(id);
    }
    c.discard_since(start);
    None
}

/// The expression with every split word written as a product, and its
/// variables, sorted.
fn rewrite(c: &Construction, rhs: &str) -> Option<(String, Vec<&'static str>, bool)> {
    if rhs.contains(['{', '[']) {
        return None;
    }
    let mut out = String::with_capacity(rhs.len() + 8);
    let mut variables: Vec<&'static str> = Vec::new();
    let mut quoted = false;
    let mut chars = rhs.char_indices().peekable();
    // whether the last character belongs to a name
    let mut in_name = false;
    let mut split_any = false;
    while let Some((start, ch)) = chars.next() {
        if ch == '"' {
            quoted = !quoted;
        }
        if quoted || !ch.is_alphabetic() || in_name {
            out.push(ch);
            in_name =
                !quoted && (ch.is_alphanumeric() || matches!(ch, '_' | '\'' | '$')) && in_name;
            continue;
        }
        let mut end = start + ch.len_utf8();
        while let Some(&(i, next)) = chars.peek() {
            if next.is_alphanumeric() || next == '_' || next == '\'' || next == '$' {
                end = i + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let word = &rhs[start..end];
        in_name = true;
        let call = rhs[end..].trim_start().starts_with(['(', '[']);
        if call && !crate::expr::names::builtin_name(word) {
            // a command reads its own arguments
            return None;
        }
        if call || c.id(word).is_some() || word.contains(['_', '\'', '$']) {
            out.push_str(word);
            continue;
        }
        let parts = split(c, word)?;
        for part in &parts {
            if let Some(&variable) = VARIABLES.iter().find(|v| **v == part.text) {
                if !variables.contains(&variable) {
                    variables.push(variable);
                }
            }
        }
        if parts.len() > 1 || parts[0].function {
            split_any = true;
            out.push_str(&product(&parts));
            // keep the product apart from what follows
            out.push(' ');
            in_name = false;
        } else {
            out.push_str(word);
        }
    }
    variables.sort_unstable();
    Some((out, variables, split_any))
}

/// One part of a split name.
struct Part<'a> {
    text: &'a str,
    /// a function of one argument, which takes the rest of the name
    function: bool,
}

/// The parts as an expression: `sinx` is `sin(x)`, `tt` is `t^2`
/// (`ExpressionNode` prints a product of a variable with itself as a
/// power), a number after a variable is a factor (`x * 2`).
fn product(parts: &[Part]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < parts.len() {
        let part = &parts[i];
        if part.function {
            let rest = product(&parts[i + 1..]);
            out.push_str(&format!("{}({rest})", part.text));
            break;
        }
        let mut count = 1;
        while part.text == "t" && parts.get(i + count).is_some_and(|next| next.text == "t") {
            count += 1;
        }
        if !out.is_empty() {
            let digit = part.text.starts_with(|ch: char| ch.is_ascii_digit());
            out.push_str(if digit { " * " } else { " " });
        }
        out.push_str(part.text);
        if count > 1 {
            out.push_str(&format!("^{count}"));
        }
        i += count;
    }
    out
}

/// The parts of a word that names no object, or `None` when a part is
/// unknown.
fn split<'a>(c: &Construction, word: &'a str) -> Option<Vec<Part<'a>>> {
    if word.len() > MAX_WORD {
        return None;
    }
    let mut parts = Vec::new();
    let mut rest = word;
    'parts: while !rest.is_empty() {
        let digits = rest
            .find(|ch: char| !ch.is_ascii_digit())
            .unwrap_or(rest.len());
        if digits > 0 {
            parts.push(Part {
                text: &rest[..digits],
                function: false,
            });
            rest = &rest[digits..];
            continue;
        }
        // the longest object label first
        let ends: Vec<usize> = rest
            .char_indices()
            .map(|(i, ch)| i + ch.len_utf8())
            .collect();
        for &end in ends
            .iter()
            .rev()
            .filter(|&&end| end > rest.chars().next().map_or(0, char::len_utf8))
        {
            let head = &rest[..end];
            let function = end < rest.len() && crate::expr::names::unary_builtin(head).is_some();
            if c.id(head).is_some() || head == "pi" || function {
                parts.push(Part {
                    text: head,
                    function,
                });
                rest = &rest[end..];
                continue 'parts;
            }
        }
        let first = rest.chars().next()?.len_utf8();
        let head = &rest[..first];
        if c.id(head).is_none() && !matches!(head, "t" | "x" | "y" | "z" | "e" | "i" | "π" | "ℯ")
        {
            return None;
        }
        parts.push(Part {
            text: head,
            function: false,
        });
        rest = &rest[first..];
    }
    Some(parts)
}

/// `name = rhs` as a function of its undefined variables, or `None` when
/// the expression has other unknowns or is no such function.
pub(crate) fn define(c: &mut Construction, name: &str, rhs: &str) -> Option<Id> {
    let (rewritten, variables, split_any) = rewrite(c, rhs)?;
    let result = match variables.as_slice() {
        ["x"] if split_any => crate::expr::define_function(c, name, &rewritten, "x"),
        [] | ["x"] | ["y"] | ["z"] => return None,
        [variable] => crate::expr::define_function(c, name, &rewritten, variable),
        _ => crate::expr::define_system_function(c, name, &rewritten, &variables),
    };
    result.ok()
}
