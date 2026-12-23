//! The names a script line binds: the variables of a function definition
//! (`f(t) = t^2`) and of the commands with a local variable
//! (`Sequence(k^2, k, 1, 5)`). Where a name is bound it names no object, so a
//! rename, a deletion and the construction step leave it alone.

use crate::script::split_comment;
use crate::spreadsheet;
use std::ops::Range;

/// Names and the part of the line they are bound in.
struct Scope<'a> {
    names: Vec<&'a str>,
    ranges: Vec<Range<usize>>,
}

/// How many commands with variables, and variables of one command, a text
/// from a file can have: it may be hostile, and every name is looked up in
/// all of them.
const MAX_SAVED_SCOPES: usize = 512;
const MAX_SAVED_VARIABLES: usize = 64;

/// The bound names of one line.
pub struct Bound<'a> {
    line: &'a str,
    scopes: Vec<Scope<'a>>,
}

impl<'a> Bound<'a> {
    pub fn new(line: &'a str) -> Self {
        let mut scopes: Vec<_> = function_scope(line).into_iter().collect();
        command_scopes(line, &mut scopes, usize::MAX, usize::MAX);
        Bound { line, scopes }
    }

    /// The bound names of a text from a file. Only the expression of a
    /// function can define its variables: the argument `f(a) = x` of a
    /// command is an equation.
    pub fn of_saved_text(line: &'a str, function: bool) -> Self {
        let mut scopes: Vec<_> = function_scope(line)
            .filter(|scope| function && scope.names.len() <= MAX_SAVED_VARIABLES)
            .into_iter()
            .collect();
        command_scopes(line, &mut scopes, MAX_SAVED_SCOPES, MAX_SAVED_VARIABLES);
        Bound { line, scopes }
    }

    /// Whether the name at the byte `at` is a bound one.
    pub fn binds(&self, name: &str, at: usize) -> bool {
        self.scopes.iter().any(|scope| {
            scope.ranges.iter().any(|range| range.contains(&at)) && scope.names.contains(&name)
        })
    }

    /// Whether a variable of the line would hide the object `from` from it
    /// under the name `to`.
    pub fn captures(&self, from: &str, to: &str) -> bool {
        words(split_comment(self.line).0)
            .any(|(at, word)| word == from && !self.binds(from, at) && self.binds(to, at))
    }

    /// The names that can name objects, outside the comment.
    pub fn free_tokens(&self) -> impl Iterator<Item = &'a str> + '_ {
        words(split_comment(self.line).0)
            .filter(|&(at, word)| !self.binds(word, at))
            .map(|(_, word)| word)
    }
}

/// A journal line with `from` written as `to`, in the typed input of a
/// cell edit too: the reference renames the object in the definitions.
/// `text`: the line makes a text cell, whose input names no object.
pub fn rename_line(line: &str, from: &str, to: &str, text: bool) -> String {
    let renamed = rename_words(line, from, to);
    let edit = renamed.split_once(" = ").and_then(|(label, source)| {
        let address = spreadsheet::Address::parse(label.trim())?;
        let input = spreadsheet::stored_input(source)?;
        let input = spreadsheet::renamed_input(&input, from, to, text);
        Some(spreadsheet::edit_line(address, &input))
    });
    edit.unwrap_or(renamed)
}

/// `text` with every whole word `from` replaced by `to`, outside the quoted
/// strings and journal comments such as `# equation value`.
pub fn rename_words(text: &str, from: &str, to: &str) -> String {
    if from == to || !text.contains(from) {
        return text.to_owned();
    }
    let (text, comment) = split_comment(text);
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '\'');
    let bound = Bound::new(text);
    let mut out = String::with_capacity(text.len());
    let (mut quoted, mut escaped) = (false, false);
    let mut at = 0;
    while at < text.len() {
        let ch = text[at..].chars().next().expect("a character boundary");
        if escaped {
            escaped = false;
        } else if quoted && ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
        }
        let after = at + from.len();
        let boundary = |c: char| !word(c);
        if !quoted
            && text[at..].starts_with(from)
            && text[..at].chars().next_back().is_none_or(boundary)
            && text[after..].chars().next().is_none_or(boundary)
            && !bound.binds(from, at)
        {
            out.push_str(to);
            at = after;
            continue;
        }
        out.push(ch);
        at += ch.len_utf8();
    }
    if let Some(comment) = comment {
        out.push_str(comment);
    }
    out
}

/// The words of a line and where they start. The index of `t_{12}` is part
/// of its word, the brackets of `{t}` are not.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + text[at..].find(|c: char| c.is_alphanumeric() || c == '_')?;
        let mut end = start;
        while let Some(ch) = text[end..].chars().next() {
            if ch == '{' && text[start..end].ends_with('_') {
                end += text[end..].find('}')? + 1;
            } else if ch.is_alphanumeric() || matches!(ch, '_' | '\'') {
                end += ch.len_utf8();
            } else {
                break;
            }
        }
        at = end;
        Some((start, &text[start..end]))
    })
}

fn is_word(text: &str) -> bool {
    text.starts_with(char::is_alphabetic)
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '{' | '}' | '\''))
}

fn function_scope(line: &str) -> Option<Scope<'_>> {
    let (names, start) = parameters(line)?;
    let ranges = std::iter::once(start..line.len()).collect();
    Some(Scope { names, ranges })
}

/// The variables of a function definition (`f(s, t) = ...`), and where
/// their list starts.
fn parameters(line: &str) -> Option<(Vec<&str>, usize)> {
    let (head, rest) = line.split_once('=')?;
    // `f(A, B) == 5` is a comparison
    if rest.starts_with('=') {
        return None;
    }
    let head = head.trim_end().trim_end_matches(':').trim_end();
    let (name, variables) = head.strip_suffix(')')?.split_once('(')?;
    let start = name.len();
    let variables: Vec<&str> = variables.split(',').map(str::trim).collect();
    (is_word(name.trim()) && variables.iter().all(|variable| is_word(variable)))
        .then_some((variables, start))
}

/// An open bracket: the word before it and where its arguments start.
struct Call<'a> {
    name: &'a str,
    starts: Vec<usize>,
}

fn command_scopes<'a>(
    line: &'a str,
    scopes: &mut Vec<Scope<'a>>,
    max_scopes: usize,
    max_variables: usize,
) {
    let mut calls: Vec<Call> = Vec::new();
    let (mut quoted, mut escaped) = (false, false);
    let mut word = 0..0;
    for (at, ch) in line.char_indices() {
        if quoted {
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => quoted = true,
            '#' => return,
            '(' | '[' | '{' => calls.push(Call {
                name: if word.end == at {
                    &line[word.clone()]
                } else {
                    ""
                },
                starts: vec![at + 1],
            }),
            ',' => {
                if let Some(call) = calls.last_mut() {
                    call.starts.push(at + 1);
                }
            }
            ')' | ']' | '}' => {
                if let Some(call) = calls.pop().filter(|_| scopes.len() < max_scopes) {
                    scopes.extend(call_scope(line, &call, at, max_variables));
                }
            }
            c if c.is_alphanumeric() || c == '_' => {
                let end = at + c.len_utf8();
                word = if word.end == at {
                    word.start..end
                } else {
                    at..end
                };
            }
            _ => {}
        }
    }
}

/// The scope of a closed call: the expressions and the variables. The
/// bounds and the lists of the command are read outside them.
fn call_scope<'a>(
    line: &'a str,
    call: &Call,
    end: usize,
    max_variables: usize,
) -> Option<Scope<'a>> {
    let count = call.starts.len();
    let (expressions, variables): (Range<usize>, Vec<usize>) = match (call.name, count) {
        ("Sequence", 4 | 5) | ("Sum" | "Product", 4) | ("KeepIf" | "CountIf", 3) => (0..1, vec![1]),
        ("Curve" | "CurveCartesian", 4) => (0..1, vec![1]),
        ("Curve" | "CurveCartesian", 5) => (0..2, vec![2]),
        ("Curve" | "CurveCartesian", 6) => (0..3, vec![3]),
        ("Surface" | "Function", 7) => (0..1, vec![1, 4]),
        ("Surface", 9) => (0..3, vec![3, 6]),
        ("Zip", 3..) if count % 2 == 1 => (0..1, (1..count).step_by(2).collect()),
        ("Iteration" | "IterationList", 4..) => (0..1, (1..count - 2).collect()),
        ("BarChart", 6 | 7) => (2..3, vec![3]),
        _ => return None,
    };
    let range = |argument: usize| {
        let next = call.starts.get(argument + 1);
        call.starts[argument]..next.map_or(end, |next| next - 1)
    };
    if variables.len() > max_variables {
        return None;
    }
    let names: Vec<&str> = variables
        .iter()
        .map(|&variable| line[range(variable)].trim())
        .collect();
    let all_words = names.iter().all(|name| is_word(name));
    all_words.then(|| Scope {
        names,
        ranges: expressions.chain(variables).map(range).collect(),
    })
}
