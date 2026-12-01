// Licensed under the EUPL 1.2.

//! Elimination of a locus system beyond the small solver.
//!
//! The lexicographic basis of the kernel's small solver has an element for
//! nearly every standard monomial of the eliminated variables, so a system
//! with a nonzero-distance equation `|MQ|^2*t - 1` (the reference keeps two
//! outputs of an intersection apart, and an indexed output off the point its
//! inputs share) or with a conic as the mover's path soon exceeds that basis. For
//! these systems alone, the prover's fraction-free basis in an elimination
//! order projects the system instead.

use crate::algo::prover::{groebner_basis, Budget, Order, Poly as IntegerPolynomial};
use crate::cas::{PlanePolynomial, Poly, Rat, PLANE_X, PLANE_Y};

/// The work allowance of the elimination, in the units of a proof. The
/// system of `locusequation-classic-008` after its move takes up to 1.5
/// million of them, the envelope of the bisectors of a hyperbola's points 8.
const LARGE_WORK: u64 = 10_000_000;

/// The generators of the elimination ideal of `equations` in the Cartesian
/// variables.
pub(super) fn eliminate(equations: &[PlanePolynomial]) -> Option<Vec<Poly>> {
    let budget = Budget::new(LARGE_WORK);
    let integers = equations.iter().map(integer).collect::<Option<Vec<_>>>()?;
    let order = Order {
        split: PLANE_X,
        vars: PLANE_Y + 1,
    };
    let mut plane = Vec::new();
    for polynomial in groebner_basis(&integers, &order, &budget)? {
        if polynomial
            .terms
            .iter()
            .any(|(mono, _)| mono.uses_any(0..PLANE_X))
        {
            continue;
        }
        let mut terms = std::collections::BTreeMap::new();
        for (mono, coefficient) in &polynomial.terms {
            terms.insert(
                [mono.0[PLANE_X], mono.0[PLANE_Y], 0],
                Rat::new(coefficient.to_i128()?, 1)?,
            );
        }
        plane.push(Poly(terms));
    }
    Some(plane)
}

/// The equation with integer coefficients: scaled by the least common
/// multiple of its denominators, which does not change its zero set.
fn integer(equation: &PlanePolynomial) -> Option<IntegerPolynomial> {
    let mut multiple = 1i128;
    for (_, value) in equation.terms() {
        let divisor = gcd(multiple, value.den);
        multiple = multiple.checked_div(divisor)?.checked_mul(value.den)?;
    }
    let mut terms = Vec::new();
    for (power, value) in equation.terms() {
        let coefficient = value.num.checked_mul(multiple.checked_div(value.den)?)?;
        let mut mono = crate::algo::prover::Mono::ONE;
        mono.0[..power.len()].copy_from_slice(power);
        terms.push((
            mono,
            crate::algo::prover::Int::from_i64(i64::try_from(coefficient).ok()?),
        ));
    }
    Some(IntegerPolynomial { terms }.canonical())
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
