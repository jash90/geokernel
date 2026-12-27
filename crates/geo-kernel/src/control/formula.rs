// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/InputBoxRenderer.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/SymbolicEditor.java
//   source/shared/editor-base/src/main/java/org/geogebra/editor/share/serializer/GeoGebraSerializer.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The formula an input box shows at rest where the text goes through the
//! editor first: points, columns, matrices and lists.

/// Brackets deeper than this are written as they stand.
const MAX_DEPTH: u32 = 64;
/// An operand that is still missing.
const PLACEHOLDER: &str = r"{\bgcolor{#e6e6eb}\scalebox{1}[1.6]{\phantom{g}}}";

/// `text` inside `\text{}` (`TeXEscaper.escapeStringTextMode`).
pub(crate) fn text_formula(text: &str) -> String {
    let mut formula = String::from(r"\text{");
    for ch in text.chars() {
        match ch {
            '\n' => formula.push_str("  "),
            '-' => formula.push_str("-{}"),
            _ => push_symbol(&mut formula, ch),
        }
    }
    formula.push('}');
    formula
}

fn push_symbol(out: &mut String, ch: char) {
    match ch {
        '~' => out.push('\u{223c}'),
        '^' => out.push_str(r"\^{} "),
        '\\' => out.push_str(r"\backslash{}"),
        '%' | '$' | '#' | '&' | '{' | '}' | '_' => out.extend(['\\', ch]),
        _ => out.push(ch),
    }
}

/// The formula of an editor text: rows of equal length in braces are a
/// matrix, a column keeps the spaces of its cells.
///
/// shortcut: the operators, roots, powers, fractions and function calls of a
/// definition; add a template when a recorded formula uses another one
pub(crate) fn editor_formula(text: &str, column: bool) -> String {
    let braced = |text: &str| -> Option<Vec<String>> {
        let inner = text.trim().strip_prefix('{')?.strip_suffix('}')?;
        // `{1, 2}, {3}` are two rows without the braces of the list
        (split(text).len() == 1).then(|| split(inner))
    };
    let Some(rows) = braced(text) else {
        return Reader::new(text, column).sequence(None, 0).tex();
    };
    let cells: Option<Vec<_>> = rows.iter().map(|row| braced(row)).collect();
    match cells {
        Some(cells) if cells.iter().all(|row| row.len() == cells[0].len()) => {
            let cell = |text: &String| Reader::new(text, column).sequence(None, 0).group();
            let rows: Vec<String> = cells
                .iter()
                .map(|row| row.iter().map(cell).collect::<Vec<_>>().join(" & "))
                .collect();
            format!(r"\begin{{pmatrix}} {} \end{{pmatrix}}", rows.join(r" \\ "))
        }
        _ => Reader::new(&rows.join(","), column).sequence(None, 0).tex(),
    }
}

/// The formula supplied to an editor-key event by
/// `SymbolicEditor.getEditorStateWithQuestionMarks`. A vector supplies the
/// entries of its protected matrix, not the braces of the display formula.
/// As in MathFieldInternal.parse, an incomplete template can fail to
/// parse. The caller in that case retains the previous editor contents.
pub fn editor_state(text: &str, vector: bool) -> Option<String> {
    fn serialize(text: &str) -> Option<String> {
        if text.is_empty() {
            return Some("?".to_owned());
        }
        let mut reader = Reader::new(text, true);
        reader.script = true;
        let sequence = reader.sequence(None, 0).tex();
        (!reader.parse_failed).then_some(sequence)
    }

    if let Some(inner) = text.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        let cells = split(inner)
            .into_iter()
            .map(|row| {
                let inner = row.strip_prefix('{')?.strip_suffix('}')?;
                Some(split(inner))
            })
            .collect::<Option<Vec<_>>>();
        if let Some(rows) = cells.filter(|rows| rows.iter().all(|row| row.len() == rows[0].len())) {
            let mut entries = Vec::new();
            for row in rows {
                let cells = row
                    .iter()
                    .map(|cell| serialize(cell))
                    .collect::<Option<Vec<_>>>()?
                    .join(",");
                entries.push(if vector {
                    cells
                } else {
                    format!("{{{cells}}}")
                });
            }
            let entries = entries.join(",");
            return Some(if vector {
                format!("({entries})")
            } else {
                format!("{{{entries}}}")
            });
        }
    }
    if vector {
        Some("()".to_owned())
    } else {
        serialize(text)
    }
}

/// The parts of `text` between its top-level commas.
fn split(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut depth = 0i32;
    for ch in text.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        parts.last_mut().expect("starts with one").push(ch);
    }
    parts.iter().map(|part| part.trim().to_owned()).collect()
}

struct Item {
    tex: String,
    /// The content of a pair of round brackets, which a fraction or a power
    /// takes without them.
    inner: Option<String>,
    /// Takes braces even when it stands alone.
    template: bool,
    /// Ends the operand before it.
    operator: bool,
}

#[derive(Default)]
struct Sequence(Vec<Item>);

impl Sequence {
    fn tex(&self) -> String {
        self.0.iter().map(|item| item.tex.as_str()).collect()
    }

    fn group(&self) -> String {
        if self.0.len() > 1 || self.0.iter().any(|item| item.template) {
            format!("{{{}}}", self.tex())
        } else {
            self.tex()
        }
    }

    fn operand(mut self) -> String {
        match self.0.as_mut_slice() {
            [] => PLACEHOLDER.into(),
            [item] if item.inner.is_some() => item.inner.take().unwrap_or_default(),
            _ => self.tex(),
        }
    }

    fn push(&mut self, tex: impl Into<String>, template: bool, operator: bool) {
        self.0.push(Item {
            tex: tex.into(),
            inner: None,
            template,
            operator,
        });
    }
}

struct Reader {
    chars: Vec<char>,
    at: usize,
    keep_spaces: bool,
    script: bool,
    parse_failed: bool,
    closed: bool,
}

fn is_operator(ch: char) -> bool {
    "+-*/,;=<>≤≥≠≟∧∨±·".contains(ch)
}

impl Reader {
    fn new(text: &str, keep_spaces: bool) -> Self {
        Reader {
            chars: text.chars().collect(),
            at: 0,
            keep_spaces,
            script: false,
            parse_failed: false,
            closed: false,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(' ') {
            self.at += 1;
        }
    }

    fn sequence(&mut self, close: Option<char>, depth: u32) -> Sequence {
        let mut items = Sequence::default();
        let mut after_comma = false;
        while let Some(ch) = self.peek() {
            if close == Some(ch) {
                if after_comma {
                    items.push("?", false, false);
                }
                self.at += 1;
                self.closed = true;
                return items;
            }
            // Only empty fields of a multi-entry array get placeholders.
            // A comma in the root sequence and an empty call like sin()
            // remain plain input.
            let comma = self.script && close.is_some() && ch == ',';
            if comma && (items.0.is_empty() || after_comma) {
                items.push("?", false, false);
            }
            after_comma = comma;
            self.item(&mut items, depth);
        }
        self.closed = false;
        items
    }

    /// What follows `/` or `^`: up to the next operator, space or bracket
    /// that closes.
    fn operand(&mut self, depth: u32) -> String {
        self.skip_spaces();
        let mut items = Sequence::default();
        while let Some(ch) = self.peek() {
            let sign = ch == '-' && items.0.is_empty();
            if (is_operator(ch) && !sign) || " )]}".contains(ch) {
                break;
            }
            let bracket = "([{".contains(ch);
            self.item(&mut items, depth);
            if bracket {
                break;
            }
        }
        if self.script && items.0.is_empty() {
            self.parse_failed = true;
        }
        items.operand()
    }

    fn item(&mut self, items: &mut Sequence, depth: u32) {
        const SUPERSCRIPTS: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹";
        let start = self.at;
        let ch = self.chars[start];
        self.at += 1;
        let superscript = |ch: char| match SUPERSCRIPTS.chars().position(|digit| digit == ch) {
            Some(digit) => char::from_digit(digit as u32, 10),
            None => (ch == '⁻').then_some('-'),
        };
        let nested = depth < MAX_DEPTH;
        match ch {
            ' ' if self.script => items.push(' ', false, true),
            '(' | '[' | '{' if nested && self.script => {
                let close = match ch {
                    '(' => ')',
                    '[' => ']',
                    _ => '}',
                };
                let begin = self.at;
                let inner = self.sequence(Some(close), depth + 1).tex();
                let complete = self.closed;
                if !complete
                    && begin == self.at
                    && start > 0
                    && "/^".contains(self.chars[start - 1])
                {
                    self.parse_failed = true;
                }
                let end = if complete {
                    close.to_string()
                } else {
                    String::new()
                };
                items.push(format!("{ch}{inner}{end}"), false, false);
                if complete && ch != '[' {
                    items.0.last_mut().expect("just pushed").inner = Some(inner);
                }
            }
            ' ' => {
                let between = |ch: Option<&char>| {
                    ch.is_some_and(|&ch| !is_operator(ch) && !"()[]{} ".contains(ch))
                };
                let kept = self.keep_spaces
                    || start > 0 && self.chars[start - 1] == ';'
                    || start > 0
                        && between(self.chars.get(start - 1))
                        && between(self.chars.get(start + 1));
                if kept {
                    items.push(r"\nbsp{}", false, true);
                }
            }
            '(' if nested => {
                let inner = self.sequence(Some(')'), depth + 1);
                items.push(format!(r"\left({}\right)", inner.group()), false, false);
                items.0.last_mut().expect("just pushed").inner = Some(inner.tex());
            }
            '{' if nested => {
                let inner = self.sequence(Some('}'), depth + 1).tex();
                items.push(format!(r"\left\{{{inner}\right\}}"), false, false);
            }
            '/' if nested && self.script => {
                while items.0.last().is_some_and(|item| item.tex == " ") {
                    items.0.pop();
                }
                let from = items.0.iter().rposition(|item| item.operator);
                let top = Sequence(items.0.split_off(from.map_or(0, |at| at + 1)));
                let above = if top.0.is_empty() {
                    String::new()
                } else {
                    top.operand()
                };
                let below = self.operand(depth + 1);
                // Mixed numbers use the invisible plus for the algebra parser.
                let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
                let mut whole = String::new();
                if items.0.last().is_some_and(|item| item.tex == " ")
                    && digits(&above)
                    && digits(&below)
                {
                    let end = items.0.len() - 1;
                    let first = items.0[..end]
                        .iter()
                        .rposition(|i| !digits(&i.tex))
                        .map_or(0, |at| at + 1);
                    if first < end && (first == 0 || items.0[first - 1].operator) {
                        whole = Sequence(items.0.split_off(first)).tex();
                        whole.push('\u{2064}');
                    }
                }
                items.push(format!("({whole}({above})/({below}))"), true, false);
            }
            '/' if nested => {
                while items.0.last().is_some_and(|item| item.tex == r"\nbsp{}") {
                    items.0.pop();
                }
                let from = items.0.iter().rposition(|item| item.operator);
                let above = Sequence(items.0.split_off(from.map_or(0, |at| at + 1))).operand();
                let below = self.operand(depth + 1);
                items.push(format!(r"{{\frac{{{above}}}{{{below}}}}}"), true, false);
            }
            '^' | '_' if nested => {
                let script = self.operand(depth + 1);
                if self.script {
                    let script = script.trim();
                    if !script.is_empty() {
                        let script = if ch == '^' {
                            format!("^({script})")
                        } else {
                            format!("_{{{script}}}")
                        };
                        items.push(script, false, false);
                    }
                } else {
                    items.push(format!("{ch}{{{script}}}"), false, false);
                }
            }
            _ if self.script && superscript(ch).is_none() => {
                items.push(ch, false, is_operator(ch));
            }
            'π' => items.push(r"\pi{}", true, false),
            '°' => items.push(r"\degree{}", true, false),
            '?' => items.push(PLACEHOLDER, false, false),
            _ if superscript(ch).is_some() => {
                self.at = start;
                let mut power = String::new();
                while let Some(digit) = self.peek().and_then(superscript) {
                    power.push(digit);
                    self.at += 1;
                }
                let script = if self.script {
                    format!("^({power})")
                } else {
                    format!("^{{{power}}}")
                };
                items.push(script, false, false);
            }
            _ if ch.is_alphabetic() => {
                while self
                    .peek()
                    .is_some_and(|ch| ch.is_alphabetic() && ch != 'π')
                {
                    self.at += 1;
                }
                let name: String = self.chars[start..self.at].iter().collect();
                if self.peek() != Some('(') || !nested {
                    for ch in name.chars() {
                        items.push(ch, false, false);
                    }
                    return;
                }
                self.at += 1;
                let args = self.sequence(Some(')'), depth + 1);
                if name == "sqrt" {
                    items.push(format!(r"\sqrt{{{}}}", args.operand()), true, false);
                } else {
                    let call = format!(r"{{{{\mathrm{{{name}}}}}\left({}\right)}}", args.group());
                    items.push(call, true, false);
                }
            }
            _ => {
                let mut symbol = String::new();
                push_symbol(&mut symbol, ch);
                items.push(symbol, false, is_operator(ch));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_and_broken_editor_texts_end() {
        let deep = "(".repeat(10_000);
        assert!(editor_formula(&deep, false).len() >= deep.len());
        assert_eq!(
            editor_formula("(b c, x_1)", false),
            r"\left({b\nbsp{}c,x_{1}}\right)"
        );
        assert_eq!(
            editor_formula("(1/, )", false),
            format!(r"\left({{{{\frac{{1}}{{{PLACEHOLDER}}}}},}}\right)")
        );
    }
}
