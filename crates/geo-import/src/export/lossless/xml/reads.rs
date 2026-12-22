//! The objects a saved text reads.

use super::{raw_attributes, Node};
use geo_kernel::bound::Bound;
use geo_kernel::expr::lexed_names;
use geo_kernel::spreadsheet::Address;
use std::borrow::Cow;
use std::collections::BTreeSet;

/// A text of a node and the names of objects in it.
pub(super) struct Text<'a> {
    pub key: &'a str,
    pub value: &'a str,
    /// Where each name starts, and the name.
    pub names: Vec<(usize, &'a str)>,
}

/// Calls `visit` with every attribute of `node` and with what tells whether a
/// name would be a local variable at a place in it. The arguments of a command
/// are read together: the variable of `Sequence` is an argument of its own.
pub(super) fn texts<'a, E>(
    parent: Option<&Node<'_>>,
    node: &'a Node<'a>,
    mut visit: impl FnMut(Text<'a>, &dyn Fn(&str, usize) -> bool) -> Result<(), E>,
) -> Result<(), E> {
    let attributes = raw_attributes(node.open_tag()).map(|(key, _)| (key, &*node.attributes[key]));
    let command = parent.filter(|parent| parent.name == "command" && node.name == "input");
    let Some(command) = command else {
        return attributes.into_iter().try_for_each(|(key, value)| {
            let function = node.name == "expression" && key == "exp";
            let bound = Bound::of_saved_text(value, function);
            let binds = |name: &str, at: usize| bound.binds(name, at);
            let names = names_in(value, &binds);
            visit(Text { key, value, names }, &binds)
        });
    };
    let name = command.attributes.get("name").map_or("", String::as_str);
    let mut call = format!("{name}(");
    let arguments: Vec<_> = attributes
        .map(|(key, value)| {
            let start = call.len();
            call.push_str(value);
            call.push(',');
            (key, value, start)
        })
        .collect();
    call.pop();
    call.push(')');
    let bound = Bound::of_saved_text(&call, false);
    arguments.into_iter().try_for_each(|(key, value, start)| {
        let binds = |name: &str, at: usize| bound.binds(name, start + at);
        let names = names_in(value, &binds);
        visit(Text { key, value, names }, &binds)
    })
}

/// The label among `labels` that `name` stands for, and the primes after it:
/// `$A$1` is the cell `A1`, and `f'` is the derivative of `f` when no object
/// has that label.
pub(super) fn label_of<'a>(name: &'a str, labels: &BTreeSet<&str>) -> (Cow<'a, str>, &'a str) {
    if let Some(address) = Address::parse(name).filter(|_| name.contains('$')) {
        return (address.label().into(), "");
    }
    let mut label = name;
    while !labels.contains(label) {
        let Some(function) = label.strip_suffix('\'') else {
            return (name.into(), "");
        };
        label = function;
    }
    (label.into(), &name[label.len()..])
}

/// The names of objects in `source`. The ends of a cell range are addresses,
/// which stay when a cell moves or goes. A command may be native because its
/// argument is beyond our lexer: then every word outside the quoted strings
/// counts.
fn names_in<'a>(source: &'a str, binds: &dyn Fn(&str, usize) -> bool) -> Vec<(usize, &'a str)> {
    let offset = |name: &str| name.as_ptr() as usize - source.as_ptr() as usize;
    let names = lexed_names(source).unwrap_or_else(|| words_in(source));
    let cell = |name: &str| Address::parse(name).is_some();
    let ranges: BTreeSet<usize> = names
        .windows(2)
        .filter(|pair| {
            let between = offset(pair[0]) + pair[0].len()..offset(pair[1]);
            cell(pair[0]) && cell(pair[1]) && source[between].trim() == ":"
        })
        .flat_map(|pair| [offset(pair[0]), offset(pair[1])])
        .collect();
    names
        .into_iter()
        .map(|name| (offset(name), name))
        .filter(|&(at, name)| !ranges.contains(&at) && !binds(name, at))
        .collect()
}

fn words_in(source: &str) -> Vec<&str> {
    let next = |at: usize| source[at..].chars().next();
    let number_end = |at: usize| {
        let text = &source[at..];
        at + text
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(text.len())
    };
    let mut words = Vec::new();
    let mut quoted = false;
    let mut at = 0;
    while let Some(ch) = next(at) {
        let start = at;
        at += ch.len_utf8();
        if ch == '"' {
            quoted = !quoted;
        } else if !quoted && ch.is_ascii_digit() {
            // The letter of `1.5E-7` is no object.
            at = number_end(at);
            if matches!(next(at), Some('E' | 'e')) {
                let sign = next(at + 1).filter(|c| matches!(c, '+' | '-' | '\u{2212}'));
                let exponent = at + 1 + sign.map_or(0, char::len_utf8);
                if next(exponent).is_some_and(|c| c.is_ascii_digit()) {
                    at = number_end(exponent);
                }
            }
        } else if !quoted && (ch.is_alphabetic() || ch == '$') {
            while let Some(c) = next(at) {
                if c == '{' && source[start..at].ends_with('_') {
                    let Some(close) = source[at..].find('}') else {
                        break;
                    };
                    at += close + 1;
                } else if c.is_alphanumeric() || matches!(c, '_' | '\'' | '$') {
                    at += c.len_utf8();
                } else {
                    break;
                }
            }
            words.push(&source[start..at]);
        }
    }
    words
}
