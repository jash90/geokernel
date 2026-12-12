//! Macro definitions and calls within a formula.

use super::MAX_SOURCE;
use std::{borrow::Cow, collections::BTreeMap};

const MAX_EXPANSION_DEPTH: usize = 32;
const MAX_EXPANSION_WORK: usize = 8 * MAX_SOURCE;

#[derive(Clone)]
struct Definition {
    parameters: usize,
    body: String,
}

pub(crate) fn expand(source: &str) -> Cow<'_, str> {
    if source.len() > MAX_SOURCE
        || !(source.contains("\\newcommand") || source.contains("\\renewcommand"))
    {
        return Cow::Borrowed(source);
    }
    let mut expanded = String::new();
    let mut remaining = MAX_EXPANSION_WORK;
    if expand_into(
        source,
        &mut BTreeMap::new(),
        &mut expanded,
        &mut remaining,
        0,
    )
    .is_some()
    {
        Cow::Owned(expanded)
    } else {
        Cow::Borrowed(source)
    }
}

fn expand_into(
    mut source: &str,
    macros: &mut BTreeMap<String, Definition>,
    out: &mut String,
    remaining: &mut usize,
    depth: usize,
) -> Option<()> {
    if depth >= MAX_EXPANSION_DEPTH {
        return None;
    }
    *remaining = remaining.checked_sub(source.len())?;
    while !source.is_empty() {
        if source.starts_with('%') {
            let end = source.find('\n').unwrap_or(source.len());
            append(out, &source[..end])?;
            source = &source[end..];
            continue;
        }
        let token = take_token(&mut source)?;
        match token {
            "\\newcommand" | "\\renewcommand" => {
                let name = argument(&mut source)?.trim();
                let name = name.strip_prefix('\\')?;
                if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphabetic()) {
                    return None;
                }
                source = source.trim_start();
                let parameters = if source.starts_with('[') {
                    group(&mut source, '[', ']')?.trim().parse::<usize>().ok()?
                } else {
                    0
                };
                if parameters > 9 || (token == "\\newcommand" && macros.contains_key(name)) {
                    return None;
                }
                let body = argument(&mut source)?.to_owned();
                macros.insert(name.to_owned(), Definition { parameters, body });
            }
            _ => {
                let Some(definition) = token.strip_prefix('\\').and_then(|name| macros.get(name))
                else {
                    append(out, token)?;
                    continue;
                };
                let args: Vec<_> = (0..definition.parameters)
                    .map(|_| argument(&mut source))
                    .collect::<Option<_>>()?;
                let replacement = substitute(definition, &args)?;
                expand_into(&replacement, macros, out, remaining, depth + 1)?;
                if source.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    let last = out.rsplit_once('\\').map(|(_, tail)| tail);
                    if last.is_some_and(|tail| tail.bytes().all(|ch| ch.is_ascii_alphabetic())) {
                        append(out, " ")?;
                    }
                }
            }
        }
    }
    Some(())
}

fn substitute(def: &Definition, args: &[&str]) -> Option<String> {
    let mut out = String::new();
    let mut rest = def.body.as_str();
    while !rest.is_empty() {
        let token = take_token(&mut rest)?;
        if token == "#" {
            let index = take_token(&mut rest)?;
            if index == "#" {
                append(&mut out, "#")?;
            } else {
                let i = index.parse::<usize>().ok()?.checked_sub(1)?;
                append(&mut out, args.get(i)?)?;
            }
        } else {
            append(&mut out, token)?;
        }
    }
    Some(out)
}

fn append(out: &mut String, text: &str) -> Option<()> {
    (out.len() + text.len() <= MAX_SOURCE).then(|| out.push_str(text))
}

fn argument<'a>(source: &mut &'a str) -> Option<&'a str> {
    *source = source.trim_start();
    if source.starts_with('{') {
        group(source, '{', '}')
    } else {
        take_token(source)
    }
}

fn group<'a>(source: &mut &'a str, open: char, close: char) -> Option<&'a str> {
    *source = source.strip_prefix(open)?;
    let original = *source;
    let mut depth = 1;
    while let Some(token) = take_token(source) {
        if token.starts_with(open) {
            depth += 1;
        } else if token.starts_with(close) {
            depth -= 1;
            if depth == 0 {
                return Some(&original[..original.len() - source.len() - token.len()]);
            }
        }
    }
    None
}

fn take_token<'a>(source: &mut &'a str) -> Option<&'a str> {
    let first = source.chars().next()?;
    let len = if let Some(after) = source.strip_prefix('\\') {
        let next = after.chars().next()?;
        if next.is_ascii_alphabetic() {
            1 + after.bytes().take_while(u8::is_ascii_alphabetic).count()
        } else {
            1 + next.len_utf8()
        }
    } else {
        first.len_utf8()
    };
    let (token, rest) = source.split_at(len);
    *source = rest;
    Some(token)
}
