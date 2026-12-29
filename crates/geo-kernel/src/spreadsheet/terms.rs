// Follows GeoGebra's EUPL 1.2 Parser (expression grammar).
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! Where the parts of a term end, counted in tokens.

use crate::expr::lex::{Tok, Token};

/// Whether a factor without an operator in front can start with the token.
pub(super) fn starts_operand(tok: &Tok) -> bool {
    matches!(
        tok,
        Tok::Num(_)
            | Tok::Name { .. }
            | Tok::LParen
            | Tok::LBrace
            | Tok::Degree
            | Tok::Gradian
            | Tok::Sqrt
            | Tok::Not
            | Tok::Imaginary
            | Tok::Infinity
            | Tok::Undefined
    )
}

/// The token after the factor at `at` and what divides it (`powerdivterm`).
pub(super) fn quotient_end(tokens: &[Token], mut at: usize) -> usize {
    loop {
        at = power_end(tokens, factor_end(tokens, at));
        if !matches!(
            tokens.get(at),
            Some(Token {
                tok: Tok::Slash,
                ..
            })
        ) {
            return at;
        }
        at += 1;
        while matches!(
            tokens.get(at),
            Some(Token {
                tok: Tok::Minus | Tok::Plus,
                ..
            })
        ) {
            at += 1;
        }
    }
}

/// The token after an element with its root and its factorial.
fn factor_end(tokens: &[Token], mut at: usize) -> usize {
    while matches!(
        tokens.get(at),
        Some(Token {
            tok: Tok::Sqrt | Tok::Not,
            ..
        })
    ) {
        at += 1;
    }
    at = element_end(tokens, at);
    let factorial = tokens.get(at).is_some_and(|token| token.tok == Tok::Bang);
    at + usize::from(factorial)
}

/// The token after the element at `at`: one token, a group or a call.
pub(super) fn element_end(tokens: &[Token], mut at: usize) -> usize {
    if matches!(
        tokens.get(at),
        Some(Token {
            tok: Tok::Name { call: true, .. },
            ..
        })
    ) {
        at += 1;
    }
    let mut depth = 0;
    while let Some(token) = tokens.get(at) {
        match token.tok {
            Tok::LParen | Tok::LBrace => depth += 1,
            Tok::RParen | Tok::RBrace => depth -= 1,
            _ => {}
        }
        at += 1;
        if depth <= 0 {
            break;
        }
    }
    at
}

/// The token after the powers that start at `at`.
pub(super) fn power_end(tokens: &[Token], mut at: usize) -> usize {
    let tok = |at: usize| tokens.get(at).map(|token| &token.tok);
    loop {
        match tok(at) {
            Some(Tok::Power(_)) => at += 1,
            Some(Tok::Caret) => {
                at += 1;
                if matches!(tok(at), Some(Tok::Minus | Tok::Plus)) {
                    at += 1;
                }
                at = factor_end(tokens, at);
            }
            _ => return at,
        }
    }
}
