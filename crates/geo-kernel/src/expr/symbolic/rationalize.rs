//! Rationalization of the one-surd numerator and denominator supported by
//! GeoGebra's `RationalizableFraction` and `RationalizeFractionAlgo`.

use super::{number_value, square_root_parts, Template};
use crate::expr::{cas, eval, math, Bin, Entry, Node, Un};
use crate::{Construction, Id};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Term {
    coefficient: i64,
    radicand: u64,
}

impl Term {
    fn integer(coefficient: i64) -> Self {
        Self {
            coefficient,
            radicand: 1,
        }
    }

    fn scaled(self, by: i64) -> Option<Self> {
        Some(Self {
            coefficient: self.coefficient.checked_mul(by)?,
            ..self
        })
    }

    fn multiply(self, other: Self) -> Option<Self> {
        if self.coefficient == 0 || other.coefficient == 0 {
            return Some(Self::integer(0));
        }
        // The radicands are square-free. Their shared factors come out of the root.
        let common = gcd(self.radicand, other.radicand);
        let coefficient = self.coefficient.checked_mul(other.coefficient)?;
        Some(Self {
            coefficient: coefficient.checked_mul(common as i64)?,
            radicand: (self.radicand / common) * (other.radicand / common),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fraction {
    terms: [Term; 4],
    denominator: i64,
}

struct Side {
    terms: [Term; 2],
    has_root: bool,
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn integer(c: &Construction, e: &Entry, node: u32) -> Option<i64> {
    let value = eval::subtree(c, e, node, f64::NAN).num();
    (value.abs() <= f64::from(i32::MAX) && math::is_integer(value)).then(|| value.round() as i64)
}

fn atom(c: &Construction, e: &Entry, node: u32) -> Option<(Term, bool)> {
    match e.nodes[node as usize] {
        Node::Un(Un::Sqrt, argument) => {
            let (outer, inner) = square_root_parts(integer(c, e, argument)? as f64)?;
            Some((
                Term {
                    coefficient: i64::from(outer),
                    radicand: u64::from(inner),
                },
                true,
            ))
        }
        Node::Bin(Bin::Mul, a, b) if matches!(e.nodes[b as usize], Node::Un(Un::Sqrt, _)) => {
            let (root, has_root) = atom(c, e, b)?;
            Some((root.scaled(integer(c, e, a)?)?, has_root))
        }
        Node::Num(_) | Node::MinusOne | Node::Obj(_) => {
            Some((Term::integer(integer(c, e, node)?), false))
        }
        _ => None,
    }
}

fn side(c: &Construction, e: &Entry, node: u32) -> Option<Side> {
    let (node, factor) = match e.nodes[node as usize] {
        Node::Bin(Bin::Mul, a, b) => (b, integer(c, e, a)?),
        _ => (node, 1),
    };
    let (terms, has_root) = match e.nodes[node as usize] {
        Node::Bin(op @ (Bin::Add | Bin::Sub), a, b) => {
            let (a, left_root) = atom(c, e, a)?;
            let (b, right_root) = atom(c, e, b)?;
            if left_root == right_root {
                return None;
            }
            let b = b.scaled(if op == Bin::Sub { -factor } else { factor })?;
            ([a.scaled(factor)?, b], true)
        }
        _ => {
            let (term, has_root) = atom(c, e, node)?;
            ([term.scaled(factor)?, Term::integer(0)], has_root)
        }
    };
    Some(Side { terms, has_root })
}

pub(super) fn resolve(c: &Construction, id: Id) -> Option<Fraction> {
    let value = number_value(c, id);
    if !value.is_finite() || math::is_integer(value) {
        return None;
    }
    let e = cas::number_definition(c, id)?;
    let Node::Bin(Bin::Div, numerator, denominator) = e.nodes[e.root as usize] else {
        return None;
    };
    let num = side(c, &e, numerator)?.terms;
    let Side {
        terms: [a, b],
        has_root: true,
    } = side(c, &e, denominator)?
    else {
        return None;
    };
    let (conjugate, denominator) = if a.radicand == 1 && b.radicand == 1 {
        (
            [Term::integer(1), Term::integer(0)],
            a.coefficient.checked_add(b.coefficient)?,
        )
    } else if b.coefficient == 0 {
        (
            [
                Term {
                    coefficient: 1,
                    ..a
                },
                Term::integer(0),
            ],
            a.coefficient.checked_mul(a.radicand as i64)?,
        )
    } else {
        let norm = a
            .multiply(a)?
            .coefficient
            .checked_sub(b.multiply(b)?.coefficient)?;
        if norm == -1 {
            // `getMinusConjugate` negates a leaf on the left. A leading root
            // is kept by `SimplifyUtils.negate`.
            ([a.scaled(if a.radicand == 1 { -1 } else { 1 })?, b], 1)
        } else {
            ([a, b.scaled(-1)?], norm)
        }
    };
    if denominator == 0 || denominator == i64::MIN {
        return None;
    }

    let mut terms = [Term::integer(0); 4];
    let mut len = 0;
    for lhs in num {
        for rhs in conjugate {
            let product = lhs.multiply(rhs)?.scaled(denominator.signum())?;
            if product.coefficient == 0 {
                continue;
            }
            if let Some(term) = terms[..len]
                .iter_mut()
                .find(|t| t.radicand == product.radicand)
            {
                term.coefficient = term.coefficient.checked_add(product.coefficient)?;
            } else {
                terms[len] = product;
                len += 1;
            }
        }
    }
    let common = terms.iter().fold(denominator.unsigned_abs(), |n, t| {
        gcd(n, t.coefficient.unsigned_abs())
    });
    let denominator = (denominator.unsigned_abs() / common) as i64;
    for t in &mut terms {
        t.coefficient /= common as i64;
        t.coefficient.checked_abs()?;
    }
    terms
        .iter()
        .any(|t| t.coefficient != 0 && t.radicand > 1)
        .then_some(Fraction { terms, denominator })
}

impl Fraction {
    pub(super) fn format(self, template: Template) -> String {
        let sqrt = if template == Template::Algebra {
            "√"
        } else {
            "sqrt"
        };
        let mut terms: Vec<Term> = self
            .terms
            .into_iter()
            .filter(|t| t.coefficient != 0)
            .collect();
        let external_minus =
            self.denominator != 1 && terms.len() > 1 && terms.iter().all(|t| t.coefficient < 0);
        if external_minus {
            for t in &mut terms {
                t.coefficient = -t.coefficient;
            }
        }
        let roots_first = terms.len() > 2 || terms.iter().all(|t| t.coefficient < 0);
        terms.sort_by(|a, b| {
            let rank = |t: &Term| (t.coefficient < 0, (t.radicand == 1) == roots_first);
            rank(a).cmp(&rank(b)).then_with(|| {
                if a.coefficient < 0 && b.coefficient < 0 {
                    a.radicand.cmp(&b.radicand)
                } else {
                    let value = |t: &Term| (t.coefficient as f64) * (t.radicand as f64).sqrt();
                    value(b).total_cmp(&value(a))
                }
            })
        });
        let mut numerator = String::new();
        for (i, term) in terms.iter().enumerate() {
            let magnitude = term.coefficient.unsigned_abs();
            let negative = term.coefficient < 0;
            if i != 0 {
                numerator.push_str(if negative { " - " } else { " + " });
            } else if negative {
                numerator.push('-');
            }
            if term.radicand == 1 {
                numerator.push_str(&magnitude.to_string());
            } else if template == Template::Latex {
                if magnitude != 1 {
                    numerator.push_str(&format!(r"{magnitude} \; "));
                }
                numerator.push_str(&format!(r"\sqrt{{{}}}", term.radicand));
            } else if magnitude == 1 {
                if i == 0 && negative {
                    numerator.push_str(&format!("({sqrt}({}))", term.radicand));
                } else {
                    numerator.push_str(&format!("{sqrt}({})", term.radicand));
                }
            } else {
                numerator.push_str(&format!("{magnitude}{sqrt}({})", term.radicand));
            }
        }
        let den = self.denominator;
        if den == 1 {
            numerator
        } else if template == Template::Latex {
            let sign = if external_minus { "-" } else { "" };
            format!(r"{sign}\frac{{{numerator}}}{{{den}}}")
        } else if external_minus {
            format!("-(({numerator}) / {den})")
        } else if terms.len() > 1
            || (terms[0].coefficient.unsigned_abs() > 1 && terms[0].radicand > 1)
        {
            format!("({numerator}) / {den}")
        } else {
            format!("{numerator} / {den}")
        }
    }
}
