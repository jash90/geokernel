//! XML of a point step after one of its inputs loses its label.
//!
//! The input is still part of the anonymous step, so the XML writer
//! prints its definition. A named function applied to a list becomes
//! its body with the list substituted for the parameter.

use super::{
    eval,
    lex::{tokens_with_square_calls, Tok, Token},
    parse, Construction, Kind,
};
use crate::bound::Bound;
use std::collections::BTreeMap;

/// Replaces the removed inputs of a vertical step with their definitions.
/// Each entry is the right hand side and an optional function parameter.
/// Both reading the tree and growing the output spend the caller's budget.
pub fn detached_point_step(
    c: &Construction,
    retained: &Construction,
    source: &str,
    removed: &BTreeMap<&str, (&str, Option<&str>)>,
) -> Option<String> {
    detached_input(c, retained, source, removed, Form::Point)
}

/// A slider prints the label of an anonymous number in the XML
/// template. A deleted free coefficient is a numeric literal.
pub fn detached_slider_input(
    c: &Construction,
    retained: &Construction,
    source: &str,
    removed: &BTreeMap<&str, (&str, Option<&str>)>,
) -> Option<String> {
    detached_input(c, retained, source, removed, Form::Slider)
}

/// The increment panel uses the visible definition of each anonymous
/// number. Substitution does not change the grouping of the parent.
pub fn detached_slider_label(
    c: &Construction,
    retained: &Construction,
    source: &str,
    removed: &BTreeMap<&str, (&str, Option<&str>)>,
) -> Option<String> {
    detached_input(c, retained, source, removed, Form::Field)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Point,
    Slider,
    Field,
}

fn detached_input(
    c: &Construction,
    retained: &Construction,
    source: &str,
    removed: &BTreeMap<&str, (&str, Option<&str>)>,
    form: Form,
) -> Option<String> {
    let mut writer = Writer {
        c,
        form,
        removed,
        lost_index: false,
        remaining: super::MAX_SAVED_DEFINITION_BYTES,
    };
    let text = writer.expression(source, None, parse::MAX_NESTING)?;
    if text == source {
        return None;
    }
    if writer.lost_index {
        // The printer drops the anonymous list's index. The resulting
        // expression may still be numeric, e.g. Sum[L(i)*K]. Otherwise
        // the reader records the step as NaN. It must not be reattached
        // if a new object is later given the old list's label.
        let parsed = parse::parse_point_increment(retained, &text);
        if !parsed.is_ok_and(|p| matches!(p.tys[p.root as usize], super::Ty::Num(_))) {
            return Some("NaN".to_owned());
        }
    }
    Some(text)
}

struct Writer<'a> {
    c: &'a Construction,
    removed: &'a BTreeMap<&'a str, (&'a str, Option<&'a str>)>,
    form: Form,
    lost_index: bool,
    remaining: usize,
}

/// Match the argument of a call before either substituting its body
/// or deciding whether a coordinate name denotes a parameter.
fn argument_end(tokens: &[Token], i: usize) -> Option<usize> {
    if tokens.get(i + 1)?.tok != Tok::LParen {
        return None;
    }
    let mut nesting = 1;
    for (j, token) in tokens.iter().enumerate().skip(i + 2) {
        match token.tok {
            Tok::LParen => nesting += 1,
            Tok::RParen => nesting -= 1,
            _ => (),
        }
        if nesting == 0 {
            return Some(j);
        }
    }
    None
}

impl Writer<'_> {
    fn coordinate(&self, source: &str, tokens: &[Token], i: usize) -> Option<bool> {
        let end = argument_end(tokens, i)?;
        let argument = &source[tokens[i + 1].end..tokens[end].start];
        if !eval::reserve_work(argument.len() as u64) {
            return None;
        }
        let parsed = parse::parse_argument(self.c, argument).ok()?;
        Some(
            matches!(
                parsed.tys[parsed.root as usize],
                super::Ty::Vec | super::Ty::Complex
            ) || super::types::is_line(self.c, &parsed.nodes, parsed.root),
        )
    }

    fn append(&mut self, out: &mut String, text: &str) -> Option<()> {
        self.remaining = self.remaining.checked_sub(text.len())?;
        if !eval::reserve_work(text.len() as u64) {
            return None;
        }
        out.push_str(text);
        Some(())
    }

    fn expression(
        &mut self,
        source: &str,
        parameter: Option<(&str, &str)>,
        depth: u32,
    ) -> Option<String> {
        let depth = depth.checked_sub(1)?;
        if source.len() > self.remaining || !eval::reserve_work(source.len() as u64) {
            return None;
        }
        let tokens = tokens_with_square_calls(source, true).ok()?;
        let bound = Bound::of_saved_text(source, false);
        let mut out = String::new();
        let mut start = 0;
        for (i, t) in tokens.iter().enumerate() {
            if t.start < start {
                continue;
            }
            let Tok::Name { text, call } = &t.tok else {
                continue;
            };
            if bound.binds(text, t.start) {
                continue;
            }
            if let Some((_, value)) = parameter.filter(|(name, _)| name == text) {
                // In x + x(D) only the first x is the argument. In
                // x(x+1) both occurrences represent the parameter.
                if *call
                    && matches!(text.as_str(), "x" | "y" | "z")
                    && self.coordinate(source, &tokens, i)?
                {
                    continue;
                }
                self.append(&mut out, &source[start..t.start])?;
                self.append(&mut out, "(")?;
                self.append(&mut out, value)?;
                self.append(&mut out, ")")?;
                start = t.end;
                continue;
            }
            if *call && crate::bound::square_command(text, &source[t.end..]) {
                continue;
            }
            let Some(id) = self.c.id(text) else { continue };
            let Some(&(body, variable)) = self.removed.get(self.c.label(id)) else {
                continue;
            };
            if body.len() > self.remaining || !eval::reserve_work(body.len() as u64) {
                return None;
            }
            self.append(&mut out, &source[start..t.start])?;
            start = t.end;
            // The side of a polygon shares its journal entry with the
            // polygon. Its own definition uses the two point labels.
            let side;
            let body = if self.c.kind(id) == Kind::Segment && !body.starts_with("Segment(") {
                let (a, b) = self.c.side_endpoints(id)?;
                side = format!("Segment({}, {})", self.c.label(a), self.c.label(b));
                side.as_str()
            } else {
                body
            };
            let command = crate::script::split_call(body).map(|(name, _)| name);
            // The XML printer already grouped the exponent, and a
            // function call used as the base of a power. It does not
            // regroup other operands after replacing a lost label.
            let mut group = self.form != Form::Field && i > 0 && tokens[i - 1].tok == Tok::Caret;
            let mut value = match self.c.kind(id) {
                Kind::Function | Kind::List if *call => {
                    let close_index = argument_end(&tokens, i)?;
                    let open = &tokens[i + 1];
                    let close = &tokens[close_index];
                    start = close.end;
                    if self.c.kind(id) == Kind::List {
                        self.lost_index = true;
                        self.expression(body, None, depth)?
                    } else {
                        group |= tokens
                            .get(close_index + 1)
                            .is_some_and(|t| matches!(t.tok, Tok::Power(_) | Tok::Caret));
                        // AlgoDerivative and AlgoIntegral print the
                        // command itself, without the applied argument.
                        if matches!(command, Some("Derivative" | "Integral")) {
                            self.expression(body, None, depth)?
                        } else {
                            let argument =
                                self.expression(&source[open.end..close.start], parameter, depth)?;
                            self.expression(
                                body,
                                Some((variable.unwrap_or("x"), &argument)),
                                depth,
                            )?
                        }
                    }
                }
                Kind::Function => {
                    let name = variable.unwrap_or("x");
                    self.expression(body, Some((name, name)), depth)?
                }
                Kind::Number if self.c.def(id).is_free() => {
                    // A slider can have a previous free value in
                    // its definition while its current ends are reversed.
                    self.c.number(id).unwrap_or(f64::NAN).to_string()
                }
                Kind::Number => {
                    // Products and negatives already have parentheses in
                    // the label of an anonymous dependent number.
                    let xml = if self.form == Form::Field {
                        self.c.slider_step_label(body)
                    } else {
                        self.c.presentation_expression_xml(body)
                    };
                    self.expression(xml.as_deref().unwrap_or(body), None, depth)?
                }
                Kind::Point if self.c.def(id).is_free() => {
                    let crate::Value::Point { x, y } = self.c.value(id).cartesian() else {
                        return None;
                    };
                    format!("({x}, {y})")
                }
                Kind::Angle if self.c.def(id).is_free() => {
                    let radians = self.c.number(id)?;
                    if self.c.numeric_value(body) == Some(radians) {
                        body.to_owned()
                    } else {
                        format!("{}°", radians.to_degrees())
                    }
                }
                Kind::Boolean if self.c.def(id).is_free() => match self.c.value(id) {
                    crate::Value::Bool(b) => b.to_string(),
                    _ => return None,
                },
                Kind::Angle
                | Kind::Polygon
                | Kind::List
                | Kind::Boolean
                | Kind::Point
                | Kind::Vector
                | Kind::Segment
                | Kind::Line
                | Kind::Ray => self.expression(body, None, depth)?,
                _ => return None,
            };
            if let Some(
                name @ ("Derivative" | "Integral" | "Segment" | "Line" | "Ray" | "Vector"
                | "Polygon" | "Distance"),
            ) = command
            {
                // In XML brackets distinguish command names from objects.
                if let Some(inner) = value
                    .strip_prefix(name)
                    .and_then(|s| s.trim_start().strip_prefix('('))
                    .and_then(|s| s.strip_suffix(')'))
                {
                    value = format!("{name}[{inner}]");
                }
            }
            // Implicit products can otherwise concatenate adjacent
            // digits: 2n where n=3m must not print 23m.
            let previous = i.checked_sub(1).map(|p| &tokens[p].tok);
            if self.form == Form::Field && matches!(previous, Some(Tok::Caret)) {
                if let Some(power) = super::commands::text::superscript(&value) {
                    out.pop();
                    self.append(&mut out, &power)?;
                    continue;
                }
            }
            let digit = out.ends_with(|ch: char| ch.is_ascii_digit() || ch == '.');
            if self.form == Form::Field
                && (digit || matches!(previous, Some(Tok::Name { .. } | Tok::Power(_))))
            {
                if value.starts_with('-') {
                    group = true;
                } else if value.starts_with(|ch: char| ch.is_ascii_digit()) {
                    self.append(&mut out, if digit { " * " } else { "* " })?;
                }
            } else if digit {
                self.append(&mut out, " * ")?;
            }
            // Sum[2*L] with L = K + {3,4} is saved as
            // Sum[(2 * K + {3,4})] after Delete(L). A free coefficient
            // still needs separation from adjacent signs and literals.
            let literal = self.c.def(id).is_free() && self.c.kind(id) == Kind::Number;
            if literal && self.form == Form::Point {
                group = true;
            } else if (literal || self.form != Form::Point) && value.starts_with('-') {
                // Products and powers surround a negative operand.
                // An outer addition or subtraction takes its sign.
                let next = tokens.get(i + 1).map(|t| &t.tok);
                group |= matches!(previous, Some(Tok::Star))
                    || matches!(next, Some(Tok::Star | Tok::Power(_) | Tok::Caret));
                if matches!(previous, Some(Tok::Plus | Tok::Minus)) {
                    if out.ends_with(" + ") || out.ends_with(" - ") {
                        let sign = if out.ends_with(" + ") { " - " } else { " + " };
                        out.truncate(out.len() - 3);
                        self.append(&mut out, sign)?;
                        value.remove(0);
                    } else {
                        group = true;
                    }
                }
            }
            if !group {
                self.append(&mut out, &value)?;
            } else {
                self.append(&mut out, "(")?;
                self.append(&mut out, &value)?;
                self.append(&mut out, ")")?;
            }
        }
        self.append(&mut out, &source[start..])?;
        Some(out)
    }
}
