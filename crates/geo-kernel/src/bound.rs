//! The names a script line binds: the variables of a function definition
//! (`f(t) = t^2`) and of the commands with a local variable
//! (`Sequence(k^2, k, 1, 5)`). Where a name is bound it names no object, so a
//! rename, a deletion and the construction step leave it alone.

use crate::expr::{is_name_char, number_end};
use crate::script::{split_comment, unquoted};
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
        scopes.extend(awaited_scope(line));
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

    /// Whether the line binds no names.
    pub fn is_empty(&self) -> bool {
        self.scopes.is_empty()
    }

    /// Whether a command binds a name in this part of the expression.
    pub(crate) fn scoped(&self, at: usize) -> bool {
        self.scopes
            .iter()
            .any(|scope| scope.ranges.iter().any(|r| r.contains(&at)))
    }

    /// Whether the name at the byte `at` is a bound one.
    pub fn binds(&self, name: &str, at: usize) -> bool {
        self.scopes.iter().any(|scope| {
            scope.ranges.iter().any(|range| range.contains(&at)) && scope.names.contains(&name)
        })
    }

    /// The new name of an object that a variable of the line would hide from it
    /// under that name. A rename leaves the strings alone.
    pub fn captures<'n>(&self, name: &NewName<'n>) -> Option<&'n str> {
        let mut outside = unquoted(self.line).map(|(at, _)| at).peekable();
        words(split_comment(self.line).0).find_map(|(at, word)| {
            while outside.next_if(|&next| next < at).is_some() {}
            let hides = |to: &&str| !self.binds(word, at) && self.binds(to, at);
            name(word).filter(|to| outside.peek() == Some(&at) && hides(to))
        })
    }

    /// The names that can name objects, outside the comment.
    pub fn free_tokens(&self) -> impl Iterator<Item = &'a str> + '_ {
        words(split_comment(self.line).0)
            .filter(|&(at, word)| !self.binds(word, at))
            .map(|(_, word)| word)
    }
}

/// The new names of objects, by the old ones.
pub type NewName<'a> = dyn Fn(&str) -> Option<&'a str> + 'a;

/// The one object `from` gets the name `to`.
pub fn renaming<'a>(from: &'a str, to: &'a str) -> impl Fn(&str) -> Option<&'a str> + 'a {
    move |name| (name == from).then_some(to)
}

/// A journal line with the new names of objects, in the typed input of a
/// cell edit too: the reference renames the object in the definitions.
/// `text`: the line makes a text cell, whose input names no object.
pub fn rename_line(line: &str, name: &NewName, text: bool) -> String {
    let renamed = rename_words(line, name);
    let edit = renamed.split_once(" = ").and_then(|(label, source)| {
        let address = spreadsheet::Address::parse(label.trim())?;
        let input = spreadsheet::stored_input(source)?;
        let input = spreadsheet::renamed_input(&input, name, text);
        Some(spreadsheet::edit_line(address, &input))
    });
    edit.unwrap_or(renamed)
}

/// In saved expressions the brackets on a command are significant.
/// e.g. after renaming Sum to a, Sum[L] + Sum becomes Sum[L] + a.
pub fn square_command(word: &str, rest: &str) -> bool {
    rest.starts_with('[') && crate::expr::is_expression_command(word)
}

/// `text` with the new names of objects in the place of whole words, outside
/// the quoted strings and journal comments such as `# equation value`.
pub fn rename_words(text: &str, name: &NewName) -> String {
    let (text, comment) = split_comment(text);
    let mut bound = None;
    let mut out = String::with_capacity(text.len());
    let (mut quoted, mut escaped) = (false, false);
    let mut at = 0;
    while let Some(ch) = text[at..].chars().next() {
        let end = if quoted { at } else { word_end(text, at) };
        if end > at {
            let word = &text[at..end];
            let new = name(word).filter(|_| {
                !square_command(word, &text[end..])
                    && !bound
                        .get_or_insert_with(|| Bound::new(text))
                        .binds(word, at)
            });
            // `2a` with the new name `E3` is still a product
            if new.is_some_and(|new| new.starts_with('E'))
                && out.ends_with(|c: char| c.is_ascii_digit() || c == '.')
            {
                out.push(' ');
            }
            out.push_str(new.unwrap_or(word));
            at = end;
            continue;
        }
        if escaped {
            escaped = false;
        } else if quoted && ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
        }
        out.push(ch);
        at += ch.len_utf8();
    }
    if let Some(comment) = comment {
        out.push_str(comment);
    }
    out
}

/// The words of a line and where they start.
pub(crate) fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + text[at..].find(|c: char| is_name_char(c) || c == '_')?;
        at = word_end(text, start);
        Some((start, &text[start..at]))
    })
}

/// Where the word at `start` ends, as the lexer reads it: a number before the
/// name in `2a`, a name before the power in `a²`. The index of `t_{12}` is part
/// of its word, the brackets of `{t}` are not, nor are those of
/// `"t_{" + n + "}"`.
fn word_end(text: &str, start: usize) -> usize {
    if text[start..].starts_with(|c: char| c.is_ascii_digit()) {
        return number_end(text, start).unwrap_or(start + 1);
    }
    let mut end = start;
    while let Some(ch) = text[end..].chars().next() {
        if ch == '{' && text[start..end].ends_with('_') {
            let index = &text[end..];
            match index.find(['}', '"']) {
                Some(close) if index[close..].starts_with('}') => end += close + 1,
                _ => break,
            }
        } else if is_name_char(ch) || ch == '_' || (ch == '\'' && end > start) {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    end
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

/// The names in quotes that outputs wait for (`{t, "t"} = ...`): they name no
/// object.
fn awaited_scope(line: &str) -> Option<Scope<'_>> {
    let head = line.trim_start().starts_with('{').then_some(line)?;
    let (head, _) = head.split_once('=')?;
    let mut at = 0;
    let mut scope = Scope {
        names: Vec::new(),
        ranges: Vec::new(),
    };
    for (part, text) in head.split('"').enumerate() {
        if part % 2 == 1 {
            scope.names.push(text);
            scope.ranges.push(at..at + text.len());
        }
        at += text.len() + 1;
    }
    Some(scope).filter(|scope| !scope.names.is_empty())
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
