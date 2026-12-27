//! XML of a point step after one of its inputs loses its label.
//!
//! The input is still part of the anonymous step, so the XML writer
//! prints its definition. A named function applied to a list becomes
//! its body with the list substituted for the parameter.

use super::{
    eval,
    lex::{tokens_with_square_calls, Tok},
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
    let mut writer = Writer {
        c,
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
    lost_index: bool,
    remaining: usize,
}

impl Writer<'_> {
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
            self.append(&mut out, &source[start..t.start])?;
            start = t.end;
            // The XML printer already grouped the exponent, and a
            // function call used as the base of a power. It does not
            // regroup other operands after replacing a lost label.
            let mut group = i > 0 && tokens[i - 1].tok == Tok::Caret;
            let value = match self.c.kind(id) {
                Kind::Function | Kind::List if *call => {
                    let open = tokens.get(i + 1)?;
                    if open.tok != Tok::LParen {
                        return None;
                    }
                    let mut nesting = 1;
                    let close = tokens[i + 2..].iter().position(|token| {
                        match token.tok {
                            Tok::LParen => nesting += 1,
                            Tok::RParen => nesting -= 1,
                            _ => (),
                        }
                        nesting == 0
                    })?;
                    let close_index = i + 2 + close;
                    let close = &tokens[close_index];
                    start = close.end;
                    if self.c.kind(id) == Kind::List {
                        self.lost_index = true;
                        self.expression(body, None, depth)?
                    } else {
                        group |= tokens
                            .get(close_index + 1)
                            .is_some_and(|t| matches!(t.tok, Tok::Power(_) | Tok::Caret));
                        let argument =
                            self.expression(&source[open.end..close.start], parameter, depth)?;
                        self.expression(body, Some((variable.unwrap_or("x"), &argument)), depth)?
                    }
                }
                Kind::Function => {
                    let name = variable.unwrap_or("x");
                    self.expression(body, Some((name, name)), depth)?
                }
                Kind::Number if self.c.def(id).is_free() => {
                    self.c.def(id).free_scalar()?.to_string()
                }
                Kind::Boolean if self.c.def(id).is_free() => match self.c.value(id) {
                    crate::Value::Bool(b) => b.to_string(),
                    _ => return None,
                },
                Kind::Number | Kind::List | Kind::Boolean | Kind::Point | Kind::Vector => {
                    self.expression(body, None, depth)?
                }
                _ => return None,
            };
            // Sum[2*L] with L = K + {3,4} is saved as
            // Sum[(2 * K + {3,4})] after Delete(L). A free coefficient
            // still needs separation from adjacent signs and literals.
            group |= self.c.def(id).is_free() && self.c.kind(id) == Kind::Number;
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
