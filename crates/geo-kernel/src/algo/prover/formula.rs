// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/NDGDetector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/ProverBotanasMethod.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/polynomial/PTerm.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The conditions of a formula over segments.
//!
//! The reference divides the extended polynomial (the generator of the
//! elimination ideal, the thesis) by the user's polynomial and words each
//! factor of the quotient that has terms of both signs as `lhs = rhs` with
//! the positive terms on the left. Its variables follow the order of a hash
//! set of segments, which decides the sign of each factor and the order of
//! its terms and differs between two runs; here the variables follow the
//! order of creation, and a factor has a positive coefficient at its
//! largest term in the lexicographic order that ranks the segment created
//! first highest.

use std::cmp::Ordering;

use super::int::Int;
use super::poly::{Mono, Poly, MAX_VARS};
use super::Budget;
use crate::cas::{self, Poly as CasPoly, Rat, Work};
use crate::kernel::{Construction, Id};

/// The factors of a polynomial of the kernel's algebra with their powers.
type Powers = Vec<(CasPoly, u32)>;

/// The two sides of a formula subtracted, in lowest terms.
pub(super) struct Difference {
    /// The numerator, with the sign of the difference.
    pub(super) poly: Poly,
    /// Whether a segment is left in the denominator.
    pub(super) denominator: bool,
    /// Whether the denominator has a constant other than 1.
    pub(super) fractional: bool,
}

/// A statement written as an arithmetic formula over segments, with what
/// its conditions are read from.
pub(super) struct Formula {
    /// The user's polynomial `lhs - rhs` without its content, with the
    /// variable of its length for each segment.
    user: Poly,
    /// The variable of each segment's length and the segment, in the order
    /// of creation.
    lengths: Vec<(usize, Id)>,
}

impl Formula {
    pub(super) fn new(user: Poly, mut lengths: Vec<(usize, Id)>) -> Self {
        lengths.sort_by_key(|&(_, segment)| segment);
        Self {
            user: user.primitive(),
            lengths,
        }
    }

    /// The texts of the conditions of the extended polynomial `extended`
    /// (the thesis), or `None` when the reference's reading is not derivable.
    pub(super) fn conditions(
        &self,
        c: &Construction,
        extended: &Poly,
        budget: &Budget,
    ) -> Option<Vec<String>> {
        let quotient = self.quotient(extended, budget)?;
        if quotient.is_constant() {
            return Some(Vec::new());
        }
        let mut texts = Vec::new();
        for factor in self.factors(&quotient, budget)? {
            if let Some(text) = self.condition(c, &factor)? {
                texts.push(text);
            }
        }
        Some(texts)
    }

    /// Whether the reference cannot read its CAS's quotient back, which
    /// leaves the proof without an answer. It cuts the text between two
    /// factors and takes a character off both ends, so that a segment or a
    /// power beside two sums is broken; a lone segment is no expression,
    /// and neither is a fraction. `None` when the factors are not derivable.
    pub(super) fn unreadable(
        &self,
        extended: &Poly,
        difference: &Difference,
        budget: &Budget,
    ) -> Option<bool> {
        let quotient = self.quotient(extended, budget)?;
        let (segments, rest) = without_segments(&quotient, budget)?;
        if let [(v, _)] = self.lengths[..] {
            // The elimination in one variable has no repeated factors, and
            // it is not free of denominators when the formula has some.
            let (_, factors) = self.factorization(&self.user)?;
            let highest = rest.terms.iter().max_by_key(|(m, _)| m.0[v])?;
            return Some(
                self.user.terms.len() == 1
                    || factors.iter().any(|&(_, exponent)| exponent > 1)
                    || !rest.is_constant()
                        && if difference.denominator {
                            !highest.1.abs().is_unit()
                        } else {
                            difference.fractional && self.user.degree() > 1
                        },
            );
        }
        if rest.is_constant() {
            // The sign of a lone segment makes it an expression. For more
            // than one term it follows the order of a hash set, and the
            // reference has the answer in some runs only.
            let signed = match difference.poly.terms.as_slice() {
                [_] if difference.denominator => false,
                [(m, _)] if m.degree() == 1 => self.lengths.len() > 2,
                [(_, coefficient)] => coefficient.is_negative(),
                _ => true,
            };
            return Some(segments.degree() == 1 && !signed);
        }
        let Some(factors) = self.split(&rest, budget) else {
            // Different sums are read back, however many they are. A power
            // among more than three segments is not looked for.
            return (self.lengths.len() > 3
                || segments.is_one() && self.square_free(&rest, budget)?)
            .then_some(false);
        };
        let sums = factors.iter().filter(|&&(_, e)| e == 1).count();
        Some(sums > 1 && (!segments.is_one() || sums < factors.len()))
    }

    /// The quotient of the extended polynomial by the user's polynomial.
    /// Both come from the same elimination of the reference's CAS, which
    /// leaves no content.
    fn quotient(&self, extended: &Poly, budget: &Budget) -> Option<Poly> {
        let extended = self.oriented(extended.clone().primitive())?;
        let user = self.oriented(self.user.clone())?;
        extended.divide(&user, budget)
    }

    /// The exponents of a monomial, the segment created first foremost.
    fn key(&self, m: &Mono) -> Vec<u8> {
        self.lengths.iter().map(|&(v, _)| m.0[v]).collect()
    }

    /// `poly` with a positive coefficient at its largest term.
    fn oriented(&self, poly: Poly) -> Option<Poly> {
        let (_, largest) = poly.terms.iter().max_by_key(|(m, _)| self.key(m))?;
        Some(if largest.is_negative() {
            poly.neg()
        } else {
            poly
        })
    }

    /// The polynomials the reference reads from `quotient`: the factors its
    /// CAS prints. The text is cut between two sums without powers only: a
    /// power alone or followed by one other factor stays one polynomial, as
    /// does a segment before a sum. How several powers are cut is not
    /// derivable.
    fn factors(&self, quotient: &Poly, budget: &Budget) -> Option<Vec<Poly>> {
        let (segments, rest) = without_segments(quotient, budget)?;
        if rest.is_constant() {
            return Some(vec![quotient.clone()]);
        }
        let factors = self.split(&rest, budget)?;
        let powers = factors.iter().filter(|&&(_, e)| e > 1).count();
        match (powers, factors.len()) {
            (_, 1) | (1, 2) => Some(vec![quotient.clone()]),
            (0, _) if segments.is_one() => Some(factors.into_iter().map(|(p, _)| p).collect()),
            _ => None,
        }
    }

    /// The factors of `poly`, which no segment divides, with their powers.
    fn split(&self, poly: &Poly, budget: &Budget) -> Option<Vec<(Poly, u32)>> {
        if let Some(changes) = self.sign_changes(poly, budget) {
            return Some(changes.into_iter().map(|p| (p, 1)).collect());
        }
        let (used, factors) = self.factorization(poly)?;
        let mut result = Vec::with_capacity(factors.len());
        let mut product = Poly::constant(1);
        for (factor, exponent) in factors {
            let factor = self.primitive(&factor, &used)?;
            for _ in 0..exponent {
                product = product.mul(&factor, budget)?;
            }
            result.push((factor, exponent));
        }
        // Every factor and the polynomial are primitive and oriented alike.
        (product == *poly).then_some(result)
    }

    /// Whether `poly` is seen to have no factor twice: for each segment a
    /// factor that holds it stays when the others are numbers.
    fn square_free(&self, poly: &Poly, budget: &Budget) -> Option<bool> {
        for &(v, _) in self.lengths.iter().filter(|&&(v, _)| poly.uses_var(v)) {
            let others = self.lengths.iter().map(|&(w, _)| w).filter(|&w| w != v);
            let values: Vec<(usize, i64)> = others.zip((3..).step_by(4)).collect();
            let image = poly.substitute(&values, budget)?;
            let power = |p: &Poly| p.terms.iter().map(|(m, _)| m.0[v]).max();
            let (_, factors) = self.factorization(&image)?;
            if power(&image) != power(poly) || factors.iter().any(|&(_, e)| e > 1) {
                return Some(false);
            }
        }
        Some(true)
    }

    /// The kernel's factorization, which takes at most three variables, and
    /// the variables that its own stand for.
    fn factorization(&self, poly: &Poly) -> Option<(Vec<usize>, Powers)> {
        let used: Vec<usize> = self
            .lengths
            .iter()
            .map(|&(v, _)| v)
            .filter(|&v| poly.uses_var(v))
            .collect();
        if used.is_empty() || used.len() > 3 {
            return None;
        }
        let mut place = [0; MAX_VARS];
        for (index, &v) in used.iter().enumerate() {
            place[v] = index;
        }
        let mut terms = std::collections::BTreeMap::new();
        for (m, coefficient) in &poly.terms {
            let mut power = [0u8; 3];
            for (v, &e) in m.0.iter().enumerate() {
                if e != 0 {
                    power[place[v]] = e;
                }
            }
            terms.insert(power, Rat::new(coefficient.to_i128()?, 1)?);
        }
        let (_, factors) = cas::factor_poly(&CasPoly(terms), &mut Work::new(&|_| true))?;
        Some((used, factors))
    }

    /// The factors of a quotient that no segment divides. The generator of
    /// the elimination ideal is the product of the user's polynomial over
    /// the signs of the lengths, so for an irreducible one the factors are
    /// its other sign changes; `None` when their product is not `quotient`.
    fn sign_changes(&self, quotient: &Poly, budget: &Budget) -> Option<Vec<Poly>> {
        let (_, user) = without_segments(&self.user, budget)?;
        if !linear_and_irreducible(&user) {
            return None;
        }
        let user = self.oriented(user)?;
        let most = quotient.degree() / user.degree() + 1;
        let mut changes = vec![user];
        for &(v, _) in &self.lengths {
            for index in 0..changes.len() {
                let mut changed = changes[index].clone();
                budget.charge(changed.terms.len() * (changes.len() + 1))?;
                for (m, coefficient) in &mut changed.terms {
                    if m.0[v] % 2 == 1 {
                        *coefficient = coefficient.neg();
                    }
                }
                let changed = self.oriented(changed)?;
                if !changes.contains(&changed) {
                    changes.push(changed);
                }
            }
            if changes.len() as u64 > u64::from(most) {
                return None;
            }
        }
        let factors = changes.split_off(1);
        let mut product = Poly::constant(1);
        for factor in &factors {
            product = product.mul(factor, budget)?;
        }
        (product == *quotient).then_some(factors)
    }

    /// A factor of the kernel's factorization, which is monic with rational
    /// coefficients, as a primitive polynomial of the system.
    fn primitive(&self, factor: &CasPoly, used: &[usize]) -> Option<Poly> {
        let mut multiple = 1i128;
        for value in factor.0.values() {
            multiple = multiple
                .checked_div(gcd(multiple, value.den))?
                .checked_mul(value.den)?;
        }
        let mut common = 0i128;
        let mut terms = Vec::with_capacity(factor.0.len());
        for (power, value) in &factor.0 {
            let coefficient = value.num.checked_mul(multiple.checked_div(value.den)?)?;
            common = gcd(common, coefficient);
            let mut mono = Mono::ONE;
            for (index, &e) in power.iter().enumerate() {
                if e != 0 {
                    mono.0[used[index]] = e;
                }
            }
            terms.push((mono, coefficient));
        }
        let terms = terms
            .into_iter()
            .map(|(mono, coefficient)| {
                let coefficient = i64::try_from(coefficient.checked_div(common)?).ok()?;
                Some((mono, Int::from_i64(coefficient)))
            })
            .collect::<Option<Vec<_>>>()?;
        self.oriented(Poly { terms }.canonical())
    }

    /// The text of one factor as the reference words it: the terms in the
    /// order of `PTerm`, the positive ones on the left of ` = ` and the
    /// others on the right, each the segments of the term in the order of
    /// creation to their powers times the absolute coefficient.
    /// `Some(None)` for a factor that is no condition: a variable that is
    /// no segment, or terms of one sign only.
    fn condition(&self, c: &Construction, factor: &Poly) -> Option<Option<String>> {
        let local = |v: usize| self.lengths.iter().position(|&(w, _)| w == v);
        let mut terms = Vec::with_capacity(factor.terms.len());
        for (m, coefficient) in &factor.terms {
            // The variables in the order of the reference's map: largest first.
            let mut variables = Vec::new();
            for (v, &e) in m.0.iter().enumerate() {
                if e != 0 {
                    variables.push((local(v)?, e));
                }
            }
            let magnitude = long_value(coefficient)?;
            terms.push((variables, magnitude, !coefficient.is_negative()));
        }
        terms.sort_by(|a, b| term_order(&a.0, &b.0));
        let (mut lhs, mut rhs) = (String::new(), String::new());
        let (mut left, mut right) = (false, false);
        for (variables, magnitude, positive) in terms {
            let bases: Vec<(Id, u8)> = variables
                .iter()
                .map(|&(i, e)| (self.lengths[i].1, e))
                .collect();
            let text = term_text(c, &bases, magnitude)?;
            let side = match positive {
                true => (&mut lhs, &mut left),
                false => (&mut rhs, &mut right),
            };
            if *side.1 {
                side.0.push_str(" + ");
            }
            side.0.push_str(&text);
            *side.1 = true;
        }
        // A condition with terms of one sign only is uninteresting.
        if !left || !right {
            return Some(None);
        }
        Some(Some(format!("{lhs} = {rhs}")))
    }
}

/// The segments that divide `p`, as a monomial, and `p` without them.
fn without_segments(p: &Poly, budget: &Budget) -> Option<(Mono, Poly)> {
    let mut common = p.terms.first()?.0;
    for (m, _) in &p.terms {
        for (least, &e) in common.0.iter_mut().zip(&m.0) {
            *least = (*least).min(e);
        }
    }
    let divisor = Poly {
        terms: vec![(common, Int::from_i64(1))],
    };
    Some((common, p.divide(&divisor, budget)?))
}

/// Whether the primitive polynomial `p` is `a x + b` for a variable `x`, with
/// a single term `a` that shares no variable with every term of `b`: such a
/// polynomial has no factors.
fn linear_and_irreducible(p: &Poly) -> bool {
    (0..MAX_VARS).any(|x| {
        let mut with = p.terms.iter().filter(|(m, _)| m.0[x] != 0);
        let (Some((a, _)), None) = (with.next(), with.next()) else {
            return false;
        };
        a.0[x] == 1
            && (0..MAX_VARS)
                .all(|v| v == x || a.0[v] == 0 || p.terms.iter().any(|(m, _)| m.0[v] == 0))
    })
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `BigInteger.longValue` of the magnitude: its low 64 bits. The reference
/// prints larger coefficients in a scientific notation of its own.
fn long_value(coefficient: &Int) -> Option<i64> {
    let value = coefficient.abs().to_i128()? as i64;
    (value.unsigned_abs() < (1u64 << 53)).then_some(value)
}

/// One term: the segments to their powers, which a space separates, then
/// the coefficient, unless it is 1 (`NDGDetector` multiplies each node from
/// the left, the coefficient first).
fn term_text(c: &Construction, bases: &[(Id, u8)], magnitude: i64) -> Option<String> {
    if bases.is_empty() {
        return Some(magnitude.to_string());
    }
    let mut text = String::new();
    for (index, &(id, exponent)) in bases.iter().enumerate() {
        if index > 0 {
            text.push(' ');
        }
        let label = c.label(id);
        if label.is_empty() || !label.bytes().all(|b| b.is_ascii_graphic()) {
            return None;
        }
        text.push_str(label);
        if exponent > 1 {
            text.push_str(&crate::expr::superscript(&exponent.to_string())?);
        }
    }
    if magnitude != 1 {
        text.push_str(&format!(" * {magnitude}"));
    }
    Some(text)
}

/// `PTerm.compareTo` for terms given as their variables, largest first:
/// by the smallest variable, a larger one first, then by its exponent, then
/// by the next larger variables; a term with fewer variables comes first.
fn term_order(a: &[(usize, u8)], b: &[(usize, u8)]) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let (mut end_a, mut end_b) = (a.len(), b.len());
    loop {
        let (var_a, exp_a) = a[end_a - 1];
        let (var_b, exp_b) = b[end_b - 1];
        // PVariable.compareTo: a smaller number is the larger variable.
        let order = var_b.cmp(&var_a).then_with(|| exp_a.cmp(&exp_b));
        if order != Ordering::Equal {
            return order;
        }
        end_a -= 1;
        end_b -= 1;
        if end_a == 0 || end_b == 0 {
            return match (end_a == 0, end_b == 0) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Less,
                _ => Ordering::Greater,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_order_like_the_reference() {
        // Largest smallest-variable first; fewer variables first.
        assert_eq!(term_order(&[(1, 1)], &[(0, 1)]), Ordering::Less);
        assert_eq!(term_order(&[(2, 1)], &[(1, 2)]), Ordering::Less);
        assert_eq!(term_order(&[(1, 1), (0, 1)], &[(0, 2)]), Ordering::Less);
        assert_eq!(term_order(&[], &[(0, 1)]), Ordering::Greater);
        assert_eq!(
            term_order(&[(1, 2), (0, 1)], &[(1, 2), (0, 1)]),
            Ordering::Equal
        );
        assert_eq!(
            term_order(&[(1, 1), (0, 2)], &[(1, 1), (0, 1)]),
            Ordering::Greater
        );
    }

    fn budget() -> Budget {
        Budget::new(1_000_000)
    }

    fn var(index: usize) -> Poly {
        Poly::var(index)
    }

    fn conditions(user: Poly, extended: Poly) -> Option<Vec<String>> {
        let c = crate::script::load(
            "A = (0, 0)\nB = (1, 0)\ns = Segment(A, B)\nt = Segment(B, A)\nu = Segment(A, B)",
        )
        .unwrap();
        let segment = |label: &str| c.id(label).unwrap();
        let formula = Formula::new(
            user,
            vec![(0, segment("s")), (1, segment("t")), (2, segment("u"))],
        );
        formula.conditions(&c, &extended, &budget())
    }

    #[test]
    fn words_the_factors_of_the_quotient() {
        let b = budget();
        let (s, t) = (var(0), var(1));
        let square = s
            .mul(&s, &b)
            .unwrap()
            .sub(&t.mul(&t, &b).unwrap(), &b)
            .unwrap();
        // s^2 - t^2 by s + t leaves s - t; by s - t leaves s + t, no condition.
        assert_eq!(
            conditions(s.add(&t, &b).unwrap(), square.clone()),
            Some(vec!["s = t".into()])
        );
        assert_eq!(
            conditions(s.sub(&t, &b).unwrap(), square.clone()),
            Some(vec![])
        );
        // The sign of the extended polynomial does not matter.
        assert_eq!(
            conditions(s.add(&t, &b).unwrap(), square.neg()),
            Some(vec!["s = t".into()])
        );
        // A quotient that is itself a square keeps its mixed terms.
        let linear = s.sub(&t, &b).unwrap();
        let squared = linear.mul(&linear, &b).unwrap();
        let extended = squared.mul(&s.add(&t, &b).unwrap(), &b).unwrap();
        assert_eq!(
            conditions(s.add(&t, &b).unwrap(), extended),
            Some(vec!["t² + s² = s t * 2".into()])
        );
    }

    #[test]
    fn words_each_factor_of_a_product() {
        let b = budget();
        let (s, t) = (var(0), var(1));
        let square = s
            .mul(&s, &b)
            .unwrap()
            .sub(&t.mul(&t, &b).unwrap(), &b)
            .unwrap();
        let other = s.add(&t.mul(&Poly::constant(2), &b).unwrap(), &b).unwrap();
        let extended = square.mul(&other, &b).unwrap();
        // (s - t)(s + t)(s + 2t) by s + t: s - t is a condition, s + 2t is not.
        assert_eq!(
            conditions(s.add(&t, &b).unwrap(), extended.clone()),
            Some(vec!["s = t".into()])
        );
        // Neither the content nor the sign matters.
        let twice = extended.mul(&Poly::constant(2), &b).unwrap();
        assert_eq!(
            conditions(s.add(&t, &b).unwrap(), twice),
            Some(vec!["s = t".into()])
        );
        assert_eq!(
            conditions(s.add(&t, &b).unwrap(), extended.neg()),
            Some(vec!["s = t".into()])
        );
        // The user's polynomial is read without its content too.
        assert_eq!(
            conditions(
                s.add(&t, &b).unwrap().mul(&Poly::constant(-2), &b).unwrap(),
                square.clone()
            ),
            Some(vec!["s = t".into()])
        );
        // A power with one other factor is one condition.
        let linear = s.sub(&t, &b).unwrap();
        let power = square.mul(&linear, &b).unwrap().mul(&other, &b).unwrap();
        assert_eq!(
            conditions(s.add(&t, &b).unwrap(), power.clone()),
            Some(vec!["t³ * 2 + s³ = s t² * 3".into()])
        );
        // How a power among more factors is split is not derivable.
        let third = s.add(&t.mul(&Poly::constant(3), &b).unwrap(), &b).unwrap();
        let power = power.mul(&third, &b).unwrap();
        assert_eq!(conditions(s.add(&t, &b).unwrap(), power), None);
    }

    /// The conditions of `user` over the segments s, t, u, v from the
    /// product of its sign changes with `other`.
    fn four_segments(user: &Poly, other: &Poly) -> Option<Vec<String>> {
        let b = Budget::new(10_000_000);
        let c = crate::script::load(
            "A = (0, 0)\nB = (1, 0)\ns = Segment(A, B)\nt = Segment(B, A)\n\
             u = Segment(A, B)\nv = Segment(B, A)",
        )
        .unwrap();
        let lengths = ["s", "t", "u", "v"].iter().enumerate();
        let formula = Formula::new(
            user.clone(),
            lengths.map(|(v, l)| (v, c.id(l).unwrap())).collect(),
        );
        let mut changes = vec![formula.oriented(user.clone())?];
        for signs in 1..16u8 {
            let mut changed = user.clone();
            for (m, coefficient) in &mut changed.terms {
                if (0..4)
                    .filter(|&v| signs >> v & 1 == 1 && m.0[v] % 2 == 1)
                    .count()
                    % 2
                    == 1
                {
                    *coefficient = coefficient.neg();
                }
            }
            let changed = formula.oriented(changed)?;
            if !changes.contains(&changed) {
                changes.push(changed);
            }
        }
        let extended = changes
            .iter()
            .try_fold(other.clone(), |product, p| product.mul(p, &b))?;
        let mut texts = formula.conditions(&c, &extended, &b)?;
        texts.sort();
        Some(texts)
    }

    #[test]
    fn words_the_sign_changes_of_four_segments() {
        let b = budget();
        let one = Poly::constant(1);
        let sum = |p: &Poly, q: &Poly| p.add(q, &b).unwrap();
        let product = |p: &Poly, q: &Poly| p.mul(q, &b).unwrap();
        let minus = |p: &Poly, q: &Poly| p.sub(q, &b).unwrap();
        let [s, t, u, v] = [var(0), var(1), var(2), var(3)];
        // s t = u v: the other sign change has terms of one sign only.
        let chords = minus(&product(&s, &t), &product(&u, &v));
        assert_eq!(four_segments(&chords, &one), Some(vec![]));
        assert_eq!(
            four_segments(&minus(&sum(&s, &t), &sum(&u, &v)), &one),
            Some(
                [
                    "s = v + u + t",
                    "u + s = v + t",
                    "u + t + s = v",
                    "v + s = u + t",
                    "v + t + s = u",
                    "v + u + s = t",
                ]
                .map(String::from)
                .to_vec()
            )
        );
        // Another factor beside the sign changes, or a user's polynomial
        // that may have factors itself.
        assert_eq!(four_segments(&chords, &sum(&s, &t)), None);
        let factors = product(&minus(&s, &t), &minus(&u, &v));
        assert_eq!(four_segments(&factors, &one), None);
    }

    #[test]
    fn a_linear_polynomial_with_a_coprime_coefficient_is_irreducible() {
        let b = budget();
        let [x, y, z] = [var(0), var(1), var(2)];
        let product = x.mul(&y, &b).unwrap();
        assert!(linear_and_irreducible(&product.sub(&z, &b).unwrap()));
        assert!(linear_and_irreducible(
            &x.mul(&x, &b).unwrap().sub(&y, &b).unwrap()
        ));
        // x y - x, x^2 - y^2 and x y z.
        assert!(!linear_and_irreducible(&product.sub(&x, &b).unwrap()));
        let squares = x.mul(&x, &b).unwrap();
        let squares = squares.sub(&y.mul(&y, &b).unwrap(), &b).unwrap();
        assert!(!linear_and_irreducible(&squares));
        assert!(!linear_and_irreducible(&product.mul(&z, &b).unwrap()));
    }

    #[test]
    fn a_coefficient_follows_the_segments() {
        let b = budget();
        let (s, t) = (var(0), var(1));
        let twice = s.add(&s, &b).unwrap();
        let sum = twice.add(&t, &b).unwrap();
        let extended = sum.mul(&twice.sub(&t, &b).unwrap(), &b).unwrap();
        assert_eq!(conditions(sum, extended), Some(vec!["s * 2 = t".into()]));
    }

    #[test]
    fn long_values_keep_the_low_bits() {
        assert_eq!(long_value(&Int::from_i64(-7)), Some(7));
        assert_eq!(long_value(&Int::zero()), Some(0));
        assert_eq!(long_value(&Int::from_i64(1 << 53)), None);
    }
}
