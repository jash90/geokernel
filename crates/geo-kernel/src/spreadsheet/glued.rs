// Follows GeoGebra's EUPL 1.2 RelativeCopy, Parser (expression grammar) and
// VariableReplacerAlgorithm.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! Cells inside names written together, `B1C1y` or `sinB1`, in a formula
//! whose references move.

use std::cmp::Reverse;
use std::ops::Range;

use super::terms::{element_end, power_end, quotient_end, starts_operand};
use super::{move_references, Address};
use crate::expr::lex::{self, Tok, Token};
use crate::expr::names::unary_builtin;
use crate::expr::parse::compound::{joined_function, Part, Parts, LETTERS};
use crate::Construction;

/// `source` with the cell references moved to their new places, those inside
/// names written together with them. A formula that reads no moved cell stays
/// as it was typed.
pub fn move_formula(
    c: &Construction,
    source: &str,
    to: &dyn Fn(Address) -> Option<Address>,
) -> Result<String, String> {
    let split = split_names(c, source, false);
    let moved = move_references(&split, to)?;
    Ok(if moved == split {
        source.to_owned()
    } else {
        moved
    })
}

/// The formula with every cell that is glued to other factors written as a
/// factor of its own: `y^2 + B1x^2 = 36` is `y^2 + B1 x^2 = 36`, `kB1` is
/// `k B1` and `sinB1` is `sin(B1)`.
///
/// `RelativeCopy.updateCellReferences` moves the references of the parsed
/// definition, where `VariableReplacerAlgorithm` has already resolved the
/// unknown variable `B1C1x` into the product of the cells `B1` and `C1` and
/// `x` (`InputTokenizer` takes the first label that exists). The text kept
/// here has one name token, which the token passes over this text would not
/// move. The parser reads the separate factors as it reads the name, with
/// brackets where the name is one operand: `60/-B1C1^2` is `60/-(B1 C1^2)`,
/// `sin B1C1/2` is `sin (B1 C1)/2` and `√B1C1!` is `(√B1 C1)!`.
///
/// A `$` inside such a name is part of no reference (`$B$1$C$1y`, `kB$1`,
/// `B$1x`) and its cell moves like any other, while `k $B$1 x^2` keeps the
/// anchored cell (`spreadsheet-equationglued`).
///
/// Everything else stays as written: a name that is an object, a cell that
/// is none and a call.
///
/// The copy of an inverse function gives a number, whatever wrote its angle:
/// `asinB1`, `sin^-1(B1)` and `asind(B1)` are copied as `asin(B1)`
/// (`spreadsheet-splitinverse`).
pub(super) fn split_cell_products(c: &Construction, formula: &str) -> String {
    split_names(c, formula, true)
}

/// The inverse function without the degrees.
fn plain_function(name: &str) -> &str {
    match name {
        "asind" | "arcsind" => "asin",
        "acosd" | "arccosd" => "acos",
        "atand" | "arctand" => "atan",
        _ => name,
    }
}

/// The same for a copy or for the formula of an object that stays.
fn split_names(c: &Construction, formula: &str, copies: bool) -> String {
    let Ok(tokens) = lex::tokens(formula) else {
        return formula.to_owned();
    };
    let names = Names {
        c,
        locals: local_names(c, &tokens),
        function: if copies {
            plain_function
        } else {
            joined_function
        },
    };
    let mut text = Text {
        formula,
        tokens: &tokens,
        edits: Vec::new(),
    };
    // The operand of a function without brackets, `sin^2 B1C1`.
    let mut argument = None;
    let mut index = 0;
    while index < tokens.len() {
        let first = index;
        index += 1;
        let &Tok::Name { mut call, .. } = &tokens[first].tok else {
            continue;
        };
        // The lexer ends a reference with a dollar sign before the names
        // that touch it. For the reference they are one variable.
        while let Some(Tok::Name { call: next, .. }) = tokens
            .get(index)
            .filter(|next| !call && next.start == tokens[index - 1].end)
            .map(|token| &token.tok)
        {
            call = *next;
            index += 1;
        }
        let run = &formula[tokens[first].start..tokens[index - 1].end];
        if Address::parse(run).is_some() || c.resolve_label(run).is_some() {
            // A reference on its own keeps its anchors.
            continue;
        }
        if unary_builtin(run).is_some() || run.starts_with("log_{") {
            let powers = power_end(&tokens, index);
            if copies {
                text.without_degrees(first..powers);
            }
            argument = (!call).then_some(powers);
            continue;
        }
        let glued = Glued::read(&names, &run.replace('$', ""), first, call);
        let Some(glued) = glued.filter(|glued| glued.cell) else {
            continue;
        };
        text.replace(first..index, call, argument, &glued);
        if !call && matches!(glued.function, Some((_, None))) {
            // `B1sin C1`
            argument = Some(power_end(&tokens, index));
        }
    }
    text.finish()
}

/// The names of a formula that are no objects of the construction: the
/// variables of its commands (`k` of `Sequence(kB1, k, 1, 3)`) and of the
/// function it defines, with the tokens they are read in.
fn local_names(c: &Construction, tokens: &[Token]) -> Vec<(String, Range<usize>)> {
    struct Open {
        call: bool,
        start: usize,
        argument: usize,
        names: Vec<String>,
    }
    let mut open: Vec<Open> = Vec::new();
    let mut locals = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match token.tok {
            Tok::LParen | Tok::LBrace => {
                let call = token.tok == Tok::LParen
                    && at.checked_sub(1).is_some_and(|before| {
                        matches!(tokens[before].tok, Tok::Name { call: true, .. })
                    });
                open.push(Open {
                    call,
                    start: at,
                    argument: at + 1,
                    names: Vec::new(),
                });
            }
            Tok::Comma | Tok::RParen | Tok::RBrace => {
                let Some(call) = open.last_mut() else {
                    continue;
                };
                // The variable is an argument of its own.
                if let (
                    [Token {
                        tok: Tok::Name { text, .. },
                        ..
                    }],
                    true,
                ) = (&tokens[call.argument..at], call.call)
                {
                    if c.resolve_label(text).is_none() {
                        call.names.push(text.clone());
                    }
                }
                call.argument = at + 1;
                if token.tok == Tok::Comma {
                    continue;
                }
                let closed = open.pop().expect("the call just read");
                // `f(u) = uB1`
                let defines = tokens
                    .get(at + 1)
                    .is_some_and(|next| next.tok == Tok::Assign);
                let end = if defines { tokens.len() } else { at };
                let names = closed.names.into_iter();
                locals.extend(names.map(|name| (name, closed.start..end)));
            }
            _ => {}
        }
    }
    locals
}

struct Names<'a> {
    c: &'a Construction,
    function: fn(&str) -> &str,
    locals: Vec<(String, Range<usize>)>,
}

/// A name taken apart: the product of its factors and of a function of the
/// rest.
struct Glued {
    factors: Vec<String>,
    /// The function and what it takes inside the name.
    function: Option<(String, Option<String>)>,
    /// Whether a cell is among the factors. No other one moves.
    cell: bool,
}

impl Glued {
    /// The factors of the name of the token `at`, when the expression parser
    /// reads the name as their product (`Parser::compound`).
    fn read(names: &Names, name: &str, at: usize, call: bool) -> Option<Self> {
        let mut glued = Self {
            factors: Vec::new(),
            function: None,
            cell: false,
        };
        let object = |head: &str| {
            names.c.resolve_label(head).is_some()
                || names
                    .locals
                    .iter()
                    .any(|(name, tokens)| name == head && tokens.contains(&at))
        };
        let mut parts = Parts::new(name);
        while !parts.is_empty() {
            match parts.next(object, &LETTERS)? {
                Part::Number(digits) => glued.factors.push(digits.to_owned()),
                Part::Name(factor) => {
                    glued.cell |= Address::parse(factor).is_some();
                    glued.factors.push(factor.to_owned());
                }
                Part::Function(function, rest) => {
                    let argument = if rest.is_empty() {
                        None
                    } else {
                        let argument = Self::read(names, rest, at, false)?;
                        glued.cell |= argument.cell;
                        Some(argument.text())
                    };
                    glued.function = Some(((names.function)(function).to_owned(), argument));
                }
            }
        }
        // `B1sin(C1)` is a product, any other call that of a command.
        let product = glued.function.is_some() && !glued.factors.is_empty();
        (!call || product).then_some(glued)
    }

    fn text(&self) -> String {
        let mut text = self.factors.join(" ");
        if let Some((function, argument)) = &self.function {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(function);
            if let Some(argument) = argument {
                text.push_str(&format!("({argument})"));
            }
        }
        text
    }

    /// The text under a root, which leaves out the last factor.
    fn text_after_root(&self) -> String {
        let text = self.text();
        let last = match (&self.function, self.factors.split_last()) {
            (Some(_), _) if self.factors.len() > 1 => self.factors.join(" ").len(),
            (None, Some((last, first))) if first.len() > 1 => text.len() - last.len() - 1,
            _ => return text,
        };
        format!("({}){}", &text[..last], &text[last..])
    }
}

/// A formula and what replaces parts of it.
struct Text<'a> {
    formula: &'a str,
    tokens: &'a [Token],
    edits: Vec<Edit>,
}

struct Edit {
    bytes: Range<usize>,
    /// At one place a bracket closes before another text starts, and the
    /// inner one of two brackets first.
    order: (u8, Reverse<usize>),
    text: String,
}

impl Text<'_> {
    fn tok(&self, at: usize) -> Option<&Tok> {
        self.tokens.get(at).map(|token| &token.tok)
    }

    fn edit(&mut self, bytes: Range<usize>, order: u8, text: String) {
        self.edits.push(Edit {
            bytes,
            order: (order, Reverse(0)),
            text,
        });
    }

    /// Writes a function that gives degrees, `asind(` or the `sin^-1` of the
    /// tokens `name`, as the one that gives a number.
    fn without_degrees(&mut self, name: Range<usize>) {
        let [first, power @ ..] = &self.tokens[name.clone()] else {
            return;
        };
        let start = first.start;
        let written = &self.formula[start..first.end];
        let power: Vec<&Tok> = power.iter().map(|token| &token.tok).collect();
        let inverted = match power[..] {
            [&Tok::Power(n)] => n == -1.0,
            [Tok::Caret, Tok::Minus, &Tok::Num(n)] => n == 1.0,
            _ => false,
        };
        let inverse = match written {
            "sin" if inverted => "asin",
            "cos" if inverted => "acos",
            "tan" if inverted => "atan",
            _ => {
                let plain = plain_function(written);
                if plain != written {
                    self.edit(start..first.end, 2, plain.to_owned());
                }
                return;
            }
        };
        let end = self.tokens[name.end - 1].end;
        // `sin^-1(a)/2` is the inverse of a quotient, `sin⁻¹(a)/2` half of
        // an inverse, as `asin(a)/2` is.
        let quotient = power.len() > 1
            && self.tok(name.end) == Some(&Tok::LParen)
            && self.tokens[name.end].start == end;
        let space = if quotient { " " } else { "" };
        self.edit(start..end, 2, format!("{inverse}{space}"));
    }

    /// Closes a bracket of the name at the token `name` after the token
    /// before `end`.
    fn close(&mut self, name: usize, end: usize) {
        let at = self.tokens[end - 1].end;
        self.edits.push(Edit {
            bytes: at..at,
            order: (0, Reverse(name)),
            text: ")".into(),
        });
    }

    fn finish(mut self) -> String {
        self.edits
            .sort_by_key(|edit| (edit.bytes.start, edit.order));
        let mut text = String::with_capacity(self.formula.len());
        let mut at = 0;
        for edit in &self.edits {
            text.push_str(&self.formula[at..edit.bytes.start]);
            text.push_str(&edit.text);
            at = edit.bytes.end;
        }
        text.push_str(&self.formula[at..]);
        text
    }

    /// Leaves out the brackets at the end of `text`, the end of the name at
    /// the token `name`, and closes them before the token `end` instead.
    fn close_later(&mut self, text: &mut String, name: usize, end: usize) {
        while text.ends_with(')') {
            text.pop();
            self.close(name, end);
        }
    }

    /// Writes the name of the tokens `name` as its parts. `call` tells
    /// whether an argument in brackets follows it (`B1sin(C1)`), and
    /// `argument` where the operand of a function without brackets starts.
    fn replace(&mut self, name: Range<usize>, call: bool, argument: Option<usize>, glued: &Glued) {
        let first = name.start;
        let bytes = self.tokens[first].start..self.tokens[name.end - 1].end;
        let place = self.place(name, call, argument);
        let end = place.end;
        let mut text = if place.root {
            glued.text_after_root()
        } else {
            glued.text()
        };
        if let Some((function, Some(inner))) = &glued.function {
            let operand = self.tok(place.powers).is_some_and(starts_operand);
            if glued.factors.is_empty() {
                // `sinB1` is one operand, and `sinB1^2` or `sinB1°` a
                // function of all of that.
                let degree =
                    place.taken == end && place.is_factor() && self.tok(end) == Some(&Tok::Degree);
                if place.taken > end || degree {
                    text.pop();
                    self.close(first, place.taken + usize::from(degree));
                }
                self.edit(bytes, 2, text);
                return;
            }
            if call {
                self.close_later(&mut text, first, end);
                text.push(' ');
            } else if operand && place.is_factor() && !place.factorial {
                // The operand behind the name joins the argument of its
                // function: `kB1sinC1 k` is `k B1 sin(C1 k)`, `kB1sinC1^2 k`
                // is `k B1 sin^2 (C1 k)` (`makeSplitCommand`).
                let last = quotient_end(self.tokens, place.powers);
                if place.powers > end {
                    text = format!("{} {function}", glued.factors.join(" "));
                    let at = self.tokens[place.powers].start;
                    let space = if self.formula[..at].ends_with(' ') {
                        ""
                    } else {
                        " "
                    };
                    let mut inner = format!("{space}({inner})");
                    self.close_later(&mut inner, first, last);
                    self.edit(at..at, 1, inner + " ");
                } else {
                    self.close_later(&mut text, first, last);
                }
                self.edit(bytes, 2, text);
                return;
            }
        }
        // An operator that does not go to the last factor takes the whole.
        let left_out = place.taken < place.powers;
        let divided = self.tok(place.powers) == Some(&Tok::Slash);
        if place.operand || place.argument || left_out || divided {
            let at = self.tokens[place.start].start;
            // `sin²(` would be a call.
            let before = self.formula[..at].chars().next_back();
            let space = before.is_some_and(|ch| ch.is_alphanumeric() && !ch.is_ascii_digit());
            let mut open = if space { " (" } else { "(" }.to_owned();
            if place.argument && left_out {
                // `sin^2 (a)^2` would be the square of the function.
                open.push('(');
                self.close(first, place.powers);
            }
            self.close(first, place.taken);
            self.edit(at..at, 1, open);
        }
        self.edit(bytes, 2, text);
    }

    fn place(&self, name: Range<usize>, call: bool, argument: Option<usize>) -> Place {
        let end = if call {
            element_end(self.tokens, name.end)
        } else {
            name.end
        };
        let before = |at: usize| at.checked_sub(1).and_then(|at| self.tok(at));
        let root = before(name.start) == Some(&Tok::Sqrt);
        let start = name.start - usize::from(root);
        // The operator in front, before the signs of `60/-B1C1`.
        let mut signs = start;
        while matches!(before(signs), Some(Tok::Minus | Tok::Plus)) {
            signs -= 1;
        }
        let operator = before(signs);
        // `2^-B1C1^2` is `2^((-(B1 C1))^2)`.
        let negative = operator == Some(&Tok::Caret) && before(start) == Some(&Tok::Minus);
        let factorial = self.tok(end) == Some(&Tok::Bang);
        let base = end + usize::from(factorial);
        let powers = power_end(self.tokens, base);
        Place {
            start,
            end,
            root,
            operand: matches!(
                operator,
                Some(Tok::Caret | Tok::Slash | Tok::VectorProduct | Tok::InvisiblePlus)
            ),
            argument: argument == Some(start),
            factorial,
            taken: if root {
                end
            } else if factorial || negative {
                base
            } else {
                powers
            },
            powers,
        }
    }
}

/// Where a name stands in its formula, by tokens.
struct Place {
    /// The name, or the root in front of it.
    start: usize,
    end: usize,
    root: bool,
    /// Whether it is a divisor or an exponent.
    operand: bool,
    /// Whether a function without brackets takes it (`sin B1C1`).
    argument: bool,
    factorial: bool,
    /// The end of the factorial and the powers that the last factor of the
    /// name takes (`fixPowerFactorial`), and the end of all of them.
    taken: usize,
    powers: usize,
}

impl Place {
    /// Whether the name is a factor of a product (`multterm`).
    fn is_factor(&self) -> bool {
        !(self.root || self.operand || self.argument)
    }
}
