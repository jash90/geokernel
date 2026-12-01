// The projection rules follow reference commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/cas/giac/CASgiac.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::solve::{add_shifted, basis, systems, Equation, SystemRoots};
use super::{multivariate, Poly, Rat, Work};

pub(crate) const PLANE_X: usize = 8;
pub(crate) const PLANE_Y: usize = PLANE_X + 1;
const VARIABLES: usize = PLANE_Y + 1;

/// Auxiliary variables precede Cartesian x and y in the elimination order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlanePolynomial(Equation<VARIABLES>);

impl PlanePolynomial {
    pub(crate) fn constant(value: Rat) -> Self {
        if value == Rat::ZERO {
            Self(Equation::new())
        } else {
            Self(Equation::from([([0; VARIABLES], value)]))
        }
    }

    pub(crate) fn variable(index: usize) -> Self {
        let mut power = [0; VARIABLES];
        power[index] = 1;
        Self(Equation::from([(power, Rat::ONE)]))
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn add_scaled(
        mut self,
        rhs: &Self,
        scale: Rat,
        work: &mut Work<'_>,
    ) -> Option<Self> {
        add_shifted(&mut self.0, &rhs.0, [0; VARIABLES], scale, work)?;
        Some(self)
    }

    pub(crate) fn product(&self, rhs: &Self, work: &mut Work<'_>) -> Option<Self> {
        work.spend(self.0.len())?;
        let mut product = Equation::new();
        for (&power, &coefficient) in &self.0 {
            add_shifted(&mut product, &rhs.0, power, coefficient, work)?;
        }
        Some(Self(product))
    }

    /// The terms with their variable exponents.
    pub(crate) fn terms(&self) -> impl Iterator<Item = (&[u8; VARIABLES], &Rat)> {
        self.0.iter()
    }

    pub(crate) fn derivative(&self, index: usize, work: &mut Work<'_>) -> Option<Self> {
        work.spend(self.0.len())?;
        let mut derivative = Equation::new();
        for (&power, &coefficient) in &self.0 {
            let exponent = i128::from(power[index]);
            if exponent != 0 {
                let mut power = power;
                power[index] -= 1;
                derivative.insert(power, coefficient.mul(Rat::new(exponent, 1)?)?);
            }
        }
        Some(Self(derivative))
    }
}

/// The generators of the elimination ideal of `equations` in the Cartesian
/// variables, from a lexicographic basis.
pub(crate) fn eliminate_plane(
    equations: &[PlanePolynomial],
    work: &mut Work<'_>,
) -> Option<Vec<Poly>> {
    let equations = equations.iter().map(|p| p.0.clone()).collect::<Vec<_>>();
    let basis = basis(&equations, work)?;
    let mut plane = Vec::new();
    for polynomial in basis {
        work.spend(polynomial.len())?;
        // A lexicographic basis element whose leader has no auxiliary
        // exponents lies entirely in the Cartesian variables.
        if polynomial
            .last_key_value()
            .is_some_and(|(power, _)| power[..PLANE_X].iter().all(|&p| p == 0))
        {
            plane.push(Poly(
                polynomial
                    .into_iter()
                    .map(|(power, v)| ([power[PLANE_X], power[PLANE_Y], 0], v))
                    .collect(),
            ));
        }
    }
    Some(plane)
}

/// The curve of the generators `plane` of an elimination ideal in the
/// Cartesian variables, from any elimination.
pub(crate) fn project_eliminated(
    plane: Vec<Poly>,
    precision: i64,
    work: &mut Work<'_>,
) -> Option<Poly> {
    let Some(generator) = plane
        .iter()
        .min_by_key(|p| p.0.last_key_value().map(|(key, _)| *key))
    else {
        return Some(Poly::constant(Rat::ZERO));
    };
    if generator.scalar().is_some() {
        return None;
    }
    for polynomial in &plane {
        if polynomial != generator
            && multivariate::divide_exact(&polynomial.0, &generator.0, work).is_none()
        {
            return discrete_projection(plane, precision, work);
        }
    }
    // A generator without a repeated factor needs no factorization.
    if certified_square_free(generator) {
        return Some(generator.clone().primitive(work)?.1);
    }
    let (_, factors) = super::factor_poly(generator, work)?;
    let mut square_free = Poly::constant(Rat::ONE);
    for (factor, _) in factors {
        square_free = square_free.mul(&factor, work)?;
    }
    Some(square_free.primitive(work)?.1)
}

/// Whether `poly` is proven to have no repeated factor. The other
/// variables are replaced by small multiples of the main one plus a
/// nonzero constant, which keeps the total degree: then no factor turned
/// constant, so every repeated factor survives, and a square-free
/// substitution certifies the polynomial. A line through a singular point
/// of the curve repeats a root, so several lines are tried, within a work
/// allowance of their own: running out of it certifies nothing.
fn certified_square_free(poly: &Poly) -> bool {
    let mut degree = [0u32; 3];
    let mut total = 0u32;
    for power in poly.0.keys() {
        for (variable, &exponent) in power.iter().enumerate() {
            degree[variable] = degree[variable].max(u32::from(exponent));
        }
        total = total.max(power.iter().map(|&e| u32::from(e)).sum());
    }
    if total as usize > super::factor::GCD_MAX_DEGREE {
        return false;
    }
    let Some(main) = (0..3).max_by_key(|&v| (degree[v], 3 - v)) else {
        return false;
    };
    let mut work = Work::new(&|_| true);
    for constant in [1i128, 2, 3, -1, -2, -3, 4, 5, -4, -5] {
        for slope in [0i128, 1, -1, 2, -2, 3, -3] {
            let line = (main, total as usize, slope, constant);
            if square_free_on(poly, line, &mut work) == Some(true) {
                return true;
            }
        }
    }
    false
}

/// Whether `poly`, with its variables other than `main` replaced, keeps its
/// total degree and has no repeated root.
fn square_free_on(
    poly: &Poly,
    (main, total, slope, constant): (usize, usize, i128, i128),
    work: &mut Work<'_>,
) -> Option<bool> {
    let shift = Rat::new(constant, 1)?;
    let mut coefficients = vec![Rat::ZERO; total + 1];
    for (power, coefficient) in &poly.0 {
        // The term with its other variables replaced: a polynomial in the
        // main variable, (multiple * x + shift) to each exponent.
        let mut replaced = vec![Rat::ONE];
        let others = (0..3).filter(|&v| v != main);
        for (variable, rank) in others.zip(1u32..) {
            let multiple = Rat::new(slope.checked_pow(rank)?, 1)?;
            for _ in 0..power[variable] {
                work.spend(replaced.len())?;
                let mut next = vec![Rat::ZERO; replaced.len() + 1];
                for (index, value) in replaced.iter().enumerate() {
                    next[index] = next[index].add(value.mul(shift)?)?;
                    next[index + 1] = next[index + 1].add(value.mul(multiple)?)?;
                }
                replaced = next;
            }
        }
        work.spend(replaced.len())?;
        for (offset, value) in replaced.iter().enumerate() {
            let target = coefficients.get_mut(usize::from(power[main]) + offset)?;
            *target = target.add(value.mul(*coefficient)?)?;
        }
    }
    if coefficients.last() == Some(&Rat::ZERO) {
        return Some(false);
    }
    let (_, factors) = super::factor::square_free(&coefficients, work)?;
    Some(factors.iter().all(|(_, multiplicity)| *multiplicity == 1))
}

fn discrete_projection(plane: Vec<Poly>, precision: i64, work: &mut Work<'_>) -> Option<Poly> {
    let equations: Vec<_> = plane.into_iter().map(|poly| poly.0).collect();
    let SystemRoots::Finite(points) = systems(&equations, 2, work)? else {
        return None;
    };
    let mut product = Poly::constant(Rat::ONE);
    let mut seen = std::collections::BTreeSet::new();
    for point in points {
        work.spend(1)?;
        let [x, y] = point.as_slice() else {
            return None;
        };
        let x = rounded_numerator(x.value(), precision)?;
        let y = rounded_numerator(y.value(), precision)?;
        if seen.insert((x, y)) {
            let squared_offset = |p, numerator: i128, work: &mut Work<'_>| {
                let offset = Poly::variable(p).sum(
                    Poly::constant(Rat::new(numerator.checked_neg()?, i128::from(precision))?),
                    Rat::ONE,
                    work,
                )?;
                offset.mul(&offset, work)
            };
            let xx = squared_offset(0, x, work)?;
            let yy = squared_offset(1, y, work)?;
            product = product.mul(&xx.sum(yy, Rat::ONE, work)?, work)?;
        }
    }
    Some(product.primitive(work)?.1)
}

pub(crate) fn rounded_numerator(value: f64, precision: i64) -> Option<i128> {
    let scaled = value * precision as f64;
    let floor = scaled.floor();
    let rounded = floor + f64::from(scaled - floor >= 0.5);
    (rounded.abs() < i64::MAX as f64).then_some(rounded as i128)
}
