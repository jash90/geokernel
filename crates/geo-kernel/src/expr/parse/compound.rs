// Follows GeoGebra's EUPL 1.2 VariableReplacerAlgorithm, InputTokenizer,
// ExpressionNode (fixPowerFactorial, fixSqrtShort, fixMultiplyDeg) and
// FunctionParser (makeSplitCommand).
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! Names written together: `ab` for `a b`, `b2`, `sinb`, `B1sin(b)`.
//!
//! The reference reads such a name as one variable. When no object has it,
//! the name is taken apart from the left into a product, and an operator
//! that stands at the variable goes to one factor of that product.

use super::super::decimal::Dec;
use super::super::lex::{Tok, Token};
use super::super::names::unary_builtin;
use super::super::{plain_number, Bin, Node, Un};
use super::{Parser, MAX_COST, MAX_DEPTH, MAX_NESTING};
use crate::spreadsheet::Address;
use crate::Construction;

/// The longest name of [`unary_builtin`] in bytes.
const LONGEST_FUNCTION: usize = 16;

/// How an operator beside an element without brackets takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Glue {
    /// As a whole.
    #[default]
    None,
    /// A product `a(b)` or `x(a)` (`MULTIPLY_OR_FUNCTION`): a power, a
    /// factorial and a root take one factor.
    Product,
    /// A name that was taken apart: the same, and what follows a function in
    /// it may belong to the argument.
    Name,
    /// The power of such a name whose last factor is a function.
    NamePower,
}

/// The constants and variables that a name can hold beside its objects.
pub(crate) const LETTERS: [&str; 12] = [
    "pi", "Pi", "PI", "π", "ℯ", "e", "i", "x", "y", "z", "t", "θ",
];

/// What a name written together starts with.
pub(crate) enum Part<'t> {
    /// An object, a variable or a constant.
    Name(&'t str),
    Number(&'t str),
    /// A function of the rest of the name, or of what follows a name that
    /// ends with it.
    Function(&'t str, &'t str),
}

/// Takes a name apart from the left (`InputTokenizer.next`).
pub(crate) struct Parts<'t> {
    rest: &'t str,
    count: usize,
    /// Every lookup hashes a prefix. The bytes looked up are bounded apart
    /// from the number of factors.
    work: u64,
}

impl<'t> Parts<'t> {
    pub(crate) fn new(name: &'t str) -> Self {
        Self {
            rest: name,
            count: 0,
            work: MAX_COST,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    /// The next part: the longest function, a number, the first `object`
    /// (`digit` tells whether a digit follows it) or one of the `letters`.
    /// `None` when nothing that exists starts here.
    pub(crate) fn next(
        &mut self,
        object: impl Fn(&str) -> bool,
        letters: &[&str],
    ) -> Option<Part<'t>> {
        let rest = self.rest;
        if self.count >= MAX_DEPTH as usize {
            return None;
        }
        self.count += 1;
        if rest.len() <= MAX_NESTING as usize {
            let function = (1..=rest.len().min(LONGEST_FUNCTION))
                .rev()
                .filter(|&end| rest.is_char_boundary(end))
                .find(|&end| unary_builtin(&rest[..end]).is_some());
            if let Some(end) = function {
                self.rest = "";
                return Some(Part::Function(&rest[..end], &rest[end..]));
            }
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            self.rest = &rest[digits..];
            return Some(Part::Number(&rest[..digits]));
        }
        if let Some(tail) = rest.strip_prefix("deg") {
            if !tail.starts_with('_') {
                self.rest = tail;
                return Some(Part::Name("deg"));
            }
        }
        let mut in_index = false;
        for (i, ch) in rest.char_indices() {
            in_index = match ch {
                '{' => true,
                '}' => false,
                _ => in_index,
            };
            let end = i + ch.len_utf8();
            let (head, tail) = rest.split_at(end);
            if in_index || tail.starts_with(['_', '\'']) {
                continue;
            }
            self.work = self.work.checked_sub(end as u64)?;
            // `B12x` reads no cell `B1`.
            let cut =
                tail.starts_with(|ch: char| ch.is_ascii_digit()) && Address::parse(head).is_some();
            if !cut && object(head) {
                self.rest = tail;
                return Some(Part::Name(head));
            }
        }
        let letter = letters.iter().find(|&&letter| {
            rest.strip_prefix(letter)
                .is_some_and(|tail| !tail.starts_with('_'))
        })?;
        self.rest = &rest[letter.len()..];
        Some(Part::Name(&rest[..letter.len()]))
    }
}

/// Whether a call of `name` is a product with a function of the argument:
/// `asin(b)` is a call, `ksin(b)` with an object `k` is `k * sin(b)`.
pub(crate) fn splits_call(c: &Construction, name: &str) -> bool {
    let name = name.replace('$', "");
    let object = |head: &str| c.id(head).is_some();
    let mut parts = Parts::new(&name);
    while !parts.is_empty() {
        match parts.next(object, &LETTERS) {
            Some(Part::Function(..)) => return parts.count > 1,
            Some(_) => {}
            None => return false,
        }
    }
    false
}

/// `VariableReplacerAlgorithm.replaceToken` gives the inverse functions that
/// return degrees (`ArcTrigReplacer`): `asinb` is `sin⁻¹(b)`.
pub(crate) fn joined_function(name: &str) -> &str {
    match name {
        "asin" | "arcsin" => "asind",
        "acos" | "arccos" => "acosd",
        "atan" | "arctan" => "atand",
        _ => name,
    }
}

impl Parser<'_> {
    /// A name that no object, variable, function or command has.
    pub(super) fn unresolved_name(&mut self, text: &str) -> Result<u32, String> {
        let node = self.taken_apart(text)?;
        self.glued[node as usize] = Glue::Name;
        Ok(node)
    }

    fn taken_apart(&mut self, text: &str) -> Result<u32, String> {
        // `$B$1$C$1y` and `kB$1` are one variable for the reference: no
        // reference to a cell, since the name as a whole matches no
        // `spreadsheetPattern`. Its labels are looked up without the `$`
        // (`Construction.lookupLabel`), so the anchors are lost inside the
        // product: `x^2 + $B$1$C$1y^2 = 25` reads as `x^2 + B1C1y^2 = 25`.
        if text.contains('$') && Address::parse(text).is_none() {
            return self.name(&text.replace('$', ""), false);
        }
        if let Some(node) = self.compound(text)? {
            return Ok(node);
        }
        if self.split_names && text.len() > 1 && text.bytes().all(|b| b.is_ascii_alphabetic()) {
            // `VariableReplacerAlgorithm`: inside an equation a name of
            // letters that resolves as nothing is a product of one-letter
            // variables (`2xy` is `2*x*y`), while `xy` alone on the left
            // stays one unknown name
            let mut product = self.name(&text[..1], false)?;
            for k in 1..text.len() {
                let right = self.name(&text[k..k + 1], false)?;
                product = self.implicit_product(product, right);
            }
            return Ok(product);
        }
        if let Some(node) = self.letters(text)? {
            return Ok(node);
        }
        Err(format!("unknown object `{text}`"))
    }

    /// A product of single letters, the powers of the variable at the end
    /// put together (`ExpressionNode.groupPowers`).
    fn letters(&mut self, text: &str) -> Result<Option<u32>, String> {
        if text.len() > MAX_NESTING as usize || text.chars().nth(1).is_none() {
            return Ok(None);
        }
        let free = |s: &str| self.c.id(s).is_none();
        let known = text.chars().all(|letter| {
            let mut bytes = [0; 4];
            let name = &*letter.encode_utf8(&mut bytes);
            (letter.is_ascii_lowercase() || letter == 'π')
                && (matches!(letter, 'e' | 'π')
                    || letter == 'x' && !self.only_parameter
                    || self.parameter == Some(name)
                    || letter == 'i' && free("i")
                    || !free(name))
        });
        if !known {
            return Ok(None);
        }
        let variable = match self.parameter.map(|name| name.as_bytes()) {
            Some(&[name]) => char::from(name),
            _ => 'x',
        };
        let prefix = text.trim_end_matches(variable);
        let power = text.len() - prefix.len();
        let mut bytes = [0; 4];
        // An operator at the name takes one factor before that.
        if power > 1 && !self.at_operator() {
            let var = self.name(variable.encode_utf8(&mut bytes), false)?;
            let exponent = self.push(Node::Num(power as f64));
            let right = self.push(Node::Bin(Bin::Pow, var, exponent));
            if prefix.is_empty() {
                return Ok(Some(right));
            }
            let left = self.name(prefix, false)?;
            return Ok(Some(self.implicit_product(left, right)));
        }
        let mut product = None;
        for letter in text.chars() {
            let right = self.name(letter.encode_utf8(&mut bytes), false)?;
            product = Some(match product {
                Some(left) => self.implicit_product(left, right),
                None => right,
            });
        }
        Ok(product)
    }

    /// The parts of `text`, with a function that takes the rest of the name
    /// at the end. Names of single letters are left to [`Self::letters`].
    fn compound(&mut self, text: &str) -> Result<Option<u32>, String> {
        if Address::parse(text).is_some() {
            return Ok(None);
        }
        if text.bytes().all(|b| b.is_ascii_digit()) {
            // `ln2`
            return Ok(Some(self.digits(text)?));
        }
        let Some(parts) = self.parts(text) else {
            return Ok(None);
        };
        let whole = |part: &Part| match part {
            Part::Name(name) => name.chars().count() > 1,
            Part::Number(_) | Part::Function(..) => true,
        };
        if parts.len() < 2 && !matches!(parts[..], [Part::Function(..)]) || !parts.iter().any(whole)
        {
            return Ok(None);
        }
        let mut product = None;
        let last = parts.len() - 1;
        for (at, part) in parts.into_iter().enumerate() {
            let right = match part {
                Part::Name("PI") => self.name("pi", false)?,
                Part::Name(name) => self.name(name, false)?,
                Part::Number(digits) if at == last => self.digits(digits)?,
                Part::Number(digits) => self.number(digits)?,
                Part::Function(name, rest) => {
                    let op = unary_builtin(joined_function(name)).ok_or("unknown function")?;
                    if rest.is_empty() {
                        self.push(Node::FnName(op))
                    } else {
                        let argument = self.name(rest, false)?;
                        self.push(Node::Un(op, argument))
                    }
                }
            };
            product = Some(match product {
                Some(left) => self.implicit_product(left, right),
                None => right,
            });
        }
        Ok(product)
    }

    fn number(&mut self, literal: &str) -> Result<u32, String> {
        let number = plain_number(literal).ok_or("invalid number")?;
        Ok(self.push_special(number, Dec::parse(literal), None))
    }

    /// The number at the end of a name, which goes on behind a decimal point:
    /// `b2.5` is `b * 2.5`.
    fn digits(&mut self, digits: &str) -> Result<u32, String> {
        let end = self.pos.checked_sub(1).map(|at| self.toks[at].end);
        let fraction = self.toks.get(self.pos).filter(|next| {
            matches!(next.tok, Tok::Num(_))
                && end == Some(next.start)
                && self.src[next.start..].starts_with('.')
        });
        let Some(fraction) = fraction.map(|next| next.start..next.end) else {
            return self.number(digits);
        };
        self.pos += 1;
        let literal = format!("{digits}{}", &self.src[fraction]);
        self.number(&literal)
    }

    fn parts<'t>(&self, text: &'t str) -> Option<Vec<Part<'t>>> {
        let object = |head: &str| {
            self.lookup(head).is_some()
                || self.parameter == Some(head)
                || self.locals.iter().any(|(name, _)| name == head)
        };
        let letters: Vec<&str> = LETTERS
            .into_iter()
            .filter(|&letter| match letter {
                "x" => !self.only_parameter,
                "y" => self.equation,
                "z" | "t" | "θ" => false,
                _ => true,
            })
            .collect();
        let mut parts = Parts::new(text);
        let mut out = Vec::new();
        while !parts.is_empty() {
            out.push(parts.next(object, &letters)?);
        }
        Some(out)
    }

    /// `B1sin(b)`: the product of the names before the function and its
    /// value (`FunctionParser.makeSplitCommand`), one element as `a(b)` is.
    pub(super) fn split_call(&mut self, text: &str) -> Result<Option<u32>, String> {
        let splits = self
            .parts(text)
            .is_some_and(|parts| matches!(parts[..], [_, .., Part::Function(..)]));
        if !splits || !self.argument_commas().is_empty() {
            return Ok(None);
        }
        let name = self.unresolved_name(text)?;
        let product = match self.arguments()?[..] {
            [argument] => self.multiply_special(name, argument, 0),
            _ => None,
        };
        let product = product.ok_or_else(|| format!("`{text}` takes one argument"))?;
        self.glued[product as usize] = Glue::Product;
        Ok(Some(product))
    }

    /// Whether the name just read has a power and an argument in brackets
    /// that touch it, `sin²(x)` (`FUNCTION_POWER_LABEL`).
    pub(super) fn calls_power(&self) -> bool {
        let [.., Token { end: name, .. }] = self.toks[..self.pos] else {
            return false;
        };
        matches!(
            self.toks[self.pos..],
            [
                Token { tok: Tok::Power(_), start, end: power },
                Token { tok: Tok::LParen, start: open, .. },
                ..
            ] if start == name && open == power
        )
    }

    /// `sin²(x)`, one element: `sin²(x)/2` is `(sin(x)²)/2`, while `sin² x/2`
    /// is `sin(x/2)²`. A name that is no function is a factor of the
    /// argument, `x²(x + 1)` (`FunctionParser.handleTrigPower`).
    pub(super) fn power_call(&mut self, text: &str) -> Result<u32, String> {
        let name = self.name(text, false)?;
        let Some(&Tok::Power(n)) = self.peek() else {
            return Err("expected a power".into());
        };
        self.pos += 1;
        let exponent = self.superscript(n);
        let power = self.raised(name, exponent);
        let argument = self.element()?;
        let node = self.implicit_product(power, argument);
        if matches!(self.node(node), Node::Bin(Bin::Mul, ..)) {
            self.glued[node as usize] = Glue::Product;
        }
        Ok(node)
    }

    /// `left right` with a function inside the name `left`, which takes the
    /// operand behind the name into its argument (`makeSplitCommand`):
    /// `ksinb c` is `k * sin(b * c)` and `ksinb^2 c` is `k * sin(b * c)^2`,
    /// while `sinb c` is `sin(b) * c`.
    pub(super) fn split_name(&mut self, left: u32, right: u32) -> Option<u32> {
        if self.brackets[left as usize] {
            return None;
        }
        let Node::Bin(Bin::Mul, factors, last) = self.node(left) else {
            return None;
        };
        let value = match (self.glued[left as usize], self.node(last)) {
            (Glue::Name, Node::Un(op, argument)) => {
                let argument = self.appended(argument, right);
                self.push(Node::Un(op, argument))
            }
            (Glue::NamePower, Node::Bin(Bin::Pow, function, exponent)) => {
                let Node::Un(op, argument) = self.node(function) else {
                    return None;
                };
                let argument = self.appended(argument, right);
                self.inverse_or_power(op, argument, exponent)
            }
            _ => return None,
        };
        Some(self.push(Node::Bin(Bin::Mul, factors, value)))
    }

    /// The name `name` with one more factor at its end, inside the functions
    /// it ends with.
    fn appended(&mut self, name: u32, right: u32) -> u32 {
        if self.glued[name as usize] == Glue::Name {
            if let Node::Un(op, argument) = self.node(name) {
                let argument = self.appended(argument, right);
                return self.push(Node::Un(op, argument));
            }
        }
        self.implicit_product(name, right)
    }

    /// Whether the node is a name that was taken apart, or a product like
    /// `a(b)`, without brackets around it.
    fn is_glued(&self, i: u32) -> bool {
        matches!(self.glued[i as usize], Glue::Product | Glue::Name) && !self.brackets[i as usize]
    }

    /// Whether the name just read stands before a power or a factorial, or
    /// behind a root.
    fn at_operator(&self) -> bool {
        let before = self.pos.checked_sub(2).map(|at| &self.toks[at].tok);
        matches!(self.peek(), Some(Tok::Caret | Tok::Power(_) | Tok::Bang))
            || before == Some(&Tok::Sqrt)
    }

    /// `makePower`
    pub(super) fn raised(&mut self, base: u32, exponent: u32) -> u32 {
        let split = self.glued[base as usize] == Glue::Name
            && matches!(self.node(base), Node::Bin(Bin::Mul, _, last)
                if matches!(self.node(last), Node::Un(..)));
        let power =
            self.at_last_factor(base, &|p, last| p.push(Node::Bin(Bin::Pow, last, exponent)));
        if split && !self.brackets[base as usize] {
            self.glued[power as usize] = Glue::NamePower;
        }
        power
    }

    /// A power or a factorial of `operand`.
    ///
    /// The reference parses `B1x^2` as a power of the variable `B1x`,
    /// resolves the variable into the product `B1 * x` and then moves the
    /// power to the right factor of that unbracketed product
    /// (`ExpressionNode.fixPowerFactorial`): `B1x^2` is `B1 * x^2`, `B1C1!`
    /// is `B1 * C1!`, and `a(b)^2` with a number `a` is `a * b^2`, while
    /// `(B1x)^2` stays a square of the product. `sinkb^2` is `sin(k * b^2)`
    /// (`fixPowerFactorialTrig`).
    pub(super) fn at_last_factor(
        &mut self,
        operand: u32,
        apply: &dyn Fn(&mut Self, u32) -> u32,
    ) -> u32 {
        match self.node(operand) {
            Node::Bin(Bin::Mul, left, right) if self.is_glued(operand) => {
                let right = apply(self, right);
                self.push(Node::Bin(Bin::Mul, left, right))
            }
            Node::Un(op, argument) if self.is_glued(operand) => {
                let argument = match self.node(argument) {
                    Node::Bin(Bin::Mul, left, right) if self.is_glued(argument) => {
                        let right = apply(self, right);
                        self.push(Node::Bin(Bin::Mul, left, right))
                    }
                    _ => apply(self, argument),
                };
                self.push(Node::Un(op, argument))
            }
            _ => apply(self, operand),
        }
    }

    /// `√operand`: the root leaves out the last factor (`fixSqrtShort`), so
    /// `√ab` is `√a * b` and `√abc` is `√(a b) * c`.
    pub(super) fn short_root(&mut self, operand: u32) -> u32 {
        match self.node(operand) {
            Node::Bin(Bin::Mul, left, right) if self.is_glued(operand) => {
                let root = self.push(Node::Un(Un::Sqrt, left));
                self.push(Node::Bin(Bin::Mul, root, right))
            }
            _ => self.push(Node::Un(Un::Sqrt, operand)),
        }
    }

    /// `operand°`: `sinb°` is `sin(b°)` (`fixMultiplyDeg`).
    pub(super) fn in_degrees(&mut self, operand: u32, degree: u32) -> u32 {
        match self.node(operand) {
            Node::Un(op, argument) if self.is_glued(operand) => {
                let angle = self.push(Node::Bin(Bin::Mul, argument, degree));
                self.push(Node::Un(op, angle))
            }
            _ => self.push(Node::Bin(Bin::Mul, operand, degree)),
        }
    }
}
