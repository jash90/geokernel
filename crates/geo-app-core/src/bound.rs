//! The names a script line binds: the variables of a function definition
//! (`f(t) = t^2`) and of the commands with a local variable
//! (`Sequence(k^2, k, 1, 5)`). Where a name is bound it names no object, so a
//! rename, a deletion and the construction step leave it alone.

use geo_kernel::script::split_comment;
use std::ops::Range;

/// Names and the part of the line they are bound in.
struct Scope<'a> {
    names: Vec<&'a str>,
    range: Range<usize>,
}

/// The bound names of one line.
pub(crate) struct Bound<'a> {
    line: &'a str,
    scopes: Vec<Scope<'a>>,
}

impl<'a> Bound<'a> {
    pub(crate) fn new(line: &'a str) -> Self {
        let mut scopes = Vec::new();
        if let Some((names, start)) = parameters(line) {
            scopes.push(Scope {
                names,
                range: start..line.len(),
            });
        }
        command_scopes(line, &mut scopes);
        Bound { line, scopes }
    }

    /// Whether the name at the byte `at` is a bound one.
    pub(crate) fn binds(&self, name: &str, at: usize) -> bool {
        self.scopes
            .iter()
            .any(|scope| scope.range.contains(&at) && scope.names.contains(&name))
    }

    /// Whether a variable of the line would hide the object `from` from it
    /// under the name `to`.
    pub(crate) fn captures(&self, from: &str, to: &str) -> bool {
        words(split_comment(self.line).0)
            .any(|(at, word)| word == from && !self.binds(from, at) && self.binds(to, at))
    }

    /// The names that can name objects, outside the comment.
    pub(crate) fn free_tokens(&self) -> impl Iterator<Item = &'a str> + '_ {
        words(split_comment(self.line).0)
            .filter(|&(at, word)| !self.binds(word, at))
            .map(|(_, word)| word)
    }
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

fn command_scopes<'a>(line: &'a str, scopes: &mut Vec<Scope<'a>>) {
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
                if let Some(call) = calls.pop() {
                    call_scopes(line, &call, at, scopes);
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

/// The scopes of a closed call: the expressions and the variables. The
/// bounds and the lists of the command are read outside them.
fn call_scopes<'a>(line: &'a str, call: &Call, end: usize, scopes: &mut Vec<Scope<'a>>) {
    let count = call.starts.len();
    let (expressions, variables): (Range<usize>, Vec<usize>) = match (call.name, count) {
        ("Sequence", 4 | 5) | ("Sum" | "Product", 4) | ("KeepIf" | "CountIf", 3) => (0..1, vec![1]),
        ("Curve" | "CurveCartesian", 4) => (0..1, vec![1]),
        ("Curve" | "CurveCartesian", 5) => (0..2, vec![2]),
        ("Zip", 3..) if count % 2 == 1 => (0..1, (1..count).step_by(2).collect()),
        ("Iteration" | "IterationList", 4..) => (0..1, (1..count - 2).collect()),
        ("BarChart", 6 | 7) => (2..3, vec![3]),
        _ => return,
    };
    let range = |argument: usize| {
        let next = call.starts.get(argument + 1);
        call.starts[argument]..next.map_or(end, |next| next - 1)
    };
    let names: Vec<&str> = variables
        .iter()
        .map(|&variable| line[range(variable)].trim())
        .collect();
    if !names.iter().all(|name| is_word(name)) {
        return;
    }
    for argument in expressions.chain(variables) {
        scopes.push(Scope {
            names: names.clone(),
            range: range(argument),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::Workbench;

    fn free(line: &str) -> Vec<&str> {
        Bound::new(line).free_tokens().collect()
    }

    #[test]
    fn a_variable_of_a_function_names_no_object() {
        assert_eq!(free("f(t) = a t + t^2"), ["f", "a", "2"]);
        assert_eq!(free("n(n) := n + 1"), ["n", "1"]);
        assert_eq!(free("f( u , v ) = u v w"), ["f", "w"]);
        assert_eq!(free("f(2) = t"), ["f", "2", "t"]);
        assert_eq!(free("f(t) = t_{12} + {t, t_1}"), ["f", "t_{12}", "t_1"]);
        assert_eq!(free("a = f(t)"), ["a", "f", "t"]);
        assert_eq!(free("f(θ) = θ é # θ"), ["f", "é"]);
    }

    #[test]
    fn a_variable_of_a_command_is_bound_where_the_command_binds_it() {
        assert_eq!(
            free("l = Sequence(a k, k, k, 5)"),
            ["l", "Sequence", "a", "k", "5"]
        );
        assert_eq!(
            free("l = Sequence(k, 1, 5)"),
            ["l", "Sequence", "k", "1", "5"]
        );
        assert_eq!(free("l = Zip(k + m, k, {k}, m, L)"), ["l", "Zip", "k", "L"]);
        assert_eq!(
            free("l = IterationList(a + b, a, b, {a, 1}, n)"),
            ["l", "IterationList", "a", "1", "n"]
        );
        assert_eq!(
            free("c = Curve(Sum(i t, i, 1, t), t, t, 0, i)"),
            ["c", "Curve", "Sum", "1", "0", "i"]
        );
        assert_eq!(
            free("s = Sequence(\"k)\" + k, k, 1, 2) + k"),
            ["s", "Sequence", "1", "2", "k"]
        );
    }

    fn value(wb: &Workbench, label: &str) -> String {
        let c = wb.construction();
        crate::describe::object_text(c, c.id(label).unwrap())
    }

    fn workbench(script: &str) -> Workbench {
        Workbench::from_script(script).unwrap()
    }

    #[test]
    fn a_rename_leaves_the_variable_of_a_function_alone() {
        let mut wb = workbench("t = 5\nf(t) = t^2\na = f(t)\ntext = Text(f)\n");
        wb.set_scripts_allowed(true);
        wb.run_command("Rename(t, \"s\")").unwrap();
        assert!(
            wb.snapshot_text().contains("f(t) = t^2"),
            "{}",
            wb.snapshot_text()
        );
        assert!(
            wb.snapshot_text().contains("a = f(s)"),
            "{}",
            wb.snapshot_text()
        );
        wb.run_command("Rename(f, \"g\")").unwrap();
        assert!(
            wb.snapshot_text().contains("g(t) = t^2"),
            "{}",
            wb.snapshot_text()
        );
        assert!(wb.undo());
        assert!(wb.undo());
        assert!(
            wb.snapshot_text().contains("a = f(t)"),
            "{}",
            wb.snapshot_text()
        );
        let again = workbench(&wb.snapshot_text());
        assert_eq!(value(&again, "a"), value(&wb, "a"));
    }

    #[test]
    fn a_name_a_variable_would_hide_is_refused() {
        let mut wb = workbench("a = 2\nf(t) = a t\nl = Sequence(a k, k, 1, 3)\n");
        assert!(wb.rename("a", "t").is_err());
        assert!(wb.rename("a", "k").is_err());
        assert!(wb.construction().id("a").is_some());
        wb.rename("a", "b").unwrap();
        assert!(
            wb.snapshot_text().contains("f(t) = b t"),
            "{}",
            wb.snapshot_text()
        );
    }

    #[test]
    fn a_deletion_keeps_the_function_whose_variable_has_the_name() {
        let mut wb = workbench("t = 5\nf(t) = t^2\na = f(3)\nb = t + 1\n");
        let t = wb.construction().id("t").unwrap();
        assert!(wb.delete(t));
        assert_eq!(wb.construction().id("b"), None);
        assert_eq!(value(&wb, "a"), "9");
        let saved = wb.snapshot_text();
        assert!(saved.contains("f(t) = t^2"), "{saved}");
        assert!(wb.undo());
        assert_eq!(value(&wb, "b"), "6");
    }

    #[test]
    fn a_name_beyond_the_step_can_be_the_variable_of_a_command() {
        let mut wb = workbench("a = 2\nk = 5\n");
        assert!(wb.set_construction_step(0));
        wb.define("l = Sequence(k^2, k, 1, 3)").unwrap();
        wb.define("z1 = Zip(k + m, k, {1, 2}, m, {3, 4})").unwrap();
        wb.define("f(k) = k^2").unwrap();
        for line in [
            "r = Sequence(k^2, k, 1, k)",
            "r = Zip(k^2, k, {k, 2})",
            "r = KeepIf(k > 1, k, {k, 2})",
            "r = Sequence(k^2, k, 1, 3) + k",
            "f(x) = x + k",
            "r = {k, 2}",
        ] {
            assert!(wb.define(line).is_err(), "{line}");
        }
        assert_eq!(value(&wb, "l"), "{1, 4, 9}");
        assert_eq!(value(&wb, "z1"), "{4, 6}");
    }

    #[test]
    fn the_protocol_names_the_variables() {
        let mut wb = workbench("f(t) = t^2\nh(u,v) = u v\nd = Derivative(f)\n");
        wb.refresh_rows();
        let c = wb.construction();
        let seen: Vec<String> = ["f", "h", "d"]
            .iter()
            .map(|label| {
                let id = c.id(label).unwrap();
                let row = wb.current_rows().iter().find(|row| row.label == *label);
                crate::protocol::value(c, id, row)
            })
            .collect();
        assert_eq!(
            seen,
            ["f(t) = t^2", "h(u, v) = u v", "d(t) = Derivative(f)"]
        );
    }
}
