//! Composite Gauss sums for sin(x²) and cos(x²) in a point increment.
//! The rounded result of the adaptive rule is observable. A Fresnel
//! integral alone can differ by several times the file tolerance.
//! Use the primitive as the leading term of the composite rule and
//! keep its boundary corrections on fine meshes.

use super::{
    is_equal, refine, stage, Stop, ABSCISSAS_3, ABSCISSAS_5, MAX_EVALUATIONS, MAX_GAUSS_QUAD_CALLS,
    STANDARD_PRECISION, WEIGHTS_3, WEIGHTS_5,
};
use std::cell::RefCell;
use std::collections::BTreeMap;

const TERMS: usize = 15;
type Series = [f64; TERMS];

// Apply one panel to exp(t*x), centred on 0, and divide by its exact
// integral. The even series of this ratio multiplies the integral on
// every uniform mesh. Integrating a derivative leaves a boundary term.
// A rule with m points is exact up to degree 2m-1.
const fn coefficients<const N: usize>(nodes: [f64; N], weights: [f64; N]) -> Series {
    let mut result = [0.; TERMS];
    result[0] = 1.;
    let mut exact = [0.; TERMS];
    exact[0] = 1.;
    let mut j = 1;
    while j < TERMS {
        exact[j] = exact[j - 1] / (4 * (2 * j) * (2 * j + 1)) as f64;
        if j >= N {
            let mut k = 0;
            while k < N / 2 {
                let mut term = weights[k];
                let mut i = 1;
                while i <= 2 * j {
                    term *= nodes[k] / (2 * i) as f64;
                    i += 1;
                }
                result[j] += term;
                k += 1;
            }
            let mut i = 1;
            while i <= j {
                result[j] -= result[j - i] * exact[i];
                i += 1;
            }
        }
        j += 1;
    }
    result
}

const THREE: Series = coefficients(ABSCISSAS_3, WEIGHTS_3);
const FIVE: Series = coefficients(ABSCISSAS_5, WEIGHTS_5);

struct Endpoint {
    primitive: f64,
    odd: Option<Series>,
}

struct Rule<'a> {
    cosine: bool,
    charge: &'a dyn Fn(u64) -> bool,
    ends: BTreeMap<u64, Endpoint>,
    samples: RefCell<BTreeMap<u64, f64>>,
}

impl Rule<'_> {
    fn reserve(&self, n: u64) -> Result<(), Stop> {
        (self.charge)(n).then_some(()).ok_or(Stop::Exhausted)
    }

    /// The primitive vanishes at zero. Integrate the power series
    /// there. Away from zero use the continued fraction for the
    /// complementary incomplete gamma function at -i x². Its successive
    /// denominators are (2k+1/2)-i x², with numerator -k(k-1/2).
    fn primitive(&self, x: f64) -> Result<f64, Stop> {
        let b = x.abs();
        let phase = x * x;
        if x == 0. {
            return Ok(0.);
        }
        if b < 2.1 {
            self.reserve(21)?;
            let offset = usize::from(!self.cosine);
            let mut term = if self.cosine { 1. } else { phase };
            let mut sum = 0.;
            for j in 0..19 {
                let i = 2 * j + offset;
                sum += term / (2 * i + 1) as f64;
                term *= -phase * phase / ((i + 1) * (i + 2)) as f64;
            }
            return Ok(x * sum);
        }
        let depth = if b >= 4. {
            9
        } else if b >= 3. {
            13
        } else {
            24
        };
        self.reserve(2 * depth + 8)?;
        let mut re = 0.5 + 2. * depth as f64;
        let mut im = -phase;
        for k in (1..=depth).rev() {
            let k = k as f64;
            let factor = k * (k - 0.5) / (re * re + im * im);
            re = 0.5 + 2. * (k - 1.) - factor * re;
            im = -phase + factor * im;
        }
        let (sin, cos) = phase.sin_cos();
        let component = if self.cosine {
            cos * re + sin * im
        } else {
            sin * re - cos * im
        };
        Ok(x.signum()
            * ((std::f64::consts::PI / 8.).sqrt() - 0.5 * b * component / (re * re + im * im)))
    }

    // D(k+1) = 2i (x D(k) + k D(k-1)) for exp(i x²).
    // Eliminate the even derivatives to get D(k+2) from D(k), D(k-2).
    fn odd(&self, x: f64) -> Result<Series, Stop> {
        let mut odd = [0.; TERMS];
        if x == 0. {
            return Ok(odd);
        }
        self.reserve(TERMS as u64 - 1 + 4)?;
        let (sin, cos) = (x * x).sin_cos();
        let (mut r, mut s) = (0., 0.);
        let (mut u, mut v) = (-2. * x * sin, 2. * x * cos);
        odd[1] = if self.cosine { u } else { v };
        let scale = -4. * x * x;
        for (j, term) in odd.iter_mut().enumerate().skip(2) {
            let k = (2 * j - 3) as f64;
            let turn = 2. * (2. * k + 1.);
            let prev = 4. * k * (k - 1.);
            let next = (
                scale * u - turn * v + prev * r,
                scale * v + turn * u + prev * s,
            );
            (r, s) = (u, v);
            (u, v) = next;
            *term = if self.cosine { u } else { v };
        }
        Ok(odd)
    }

    fn value(&mut self, x: f64) -> Result<f64, Stop> {
        let key = x.to_bits();
        if let Some(e) = self.ends.get(&key) {
            return Ok(e.primitive);
        }
        let primitive = self.primitive(x)?;
        self.ends.insert(
            key,
            Endpoint {
                primitive,
                odd: None,
            },
        );
        Ok(primitive)
    }

    fn boundary(&mut self, a: f64, b: f64, h: f64, order: usize) -> Result<f64, Stop> {
        let integral = self.value(b)? - self.value(a)?;
        for x in [a, b] {
            let key = x.to_bits();
            if self.ends[&key].odd.is_none() {
                let odd = self.odd(x)?;
                self.ends.get_mut(&key).unwrap().odd = Some(odd);
            }
        }
        // A smaller phase change per cell damps the high order
        // terms. Keep extra terms near a stationary point where
        // powers of h also enter through the quadratic phase.
        let scale = h * (a.abs().max(b.abs()) + 1.);
        let terms = if scale <= 0.25 {
            7
        } else if scale <= 0.5 {
            9
        } else if scale <= 0.9 {
            12
        } else {
            TERMS
        };
        self.reserve((terms - order) as u64)?;
        let left = self.ends[&a.to_bits()].odd.as_ref().unwrap();
        let right = self.ends[&b.to_bits()].odd.as_ref().unwrap();
        let coeff = if order == 3 { &THREE } else { &FIVE };
        let mut sum = 0.;
        for j in (order..terms).rev() {
            sum = sum * h * h + coeff[j] * (right[j] - left[j]);
        }
        Ok(integral + sum * h.powi(2 * order as i32))
    }

    fn panel(&mut self, a: f64, b: f64) -> Result<f64, Stop> {
        let span = b - a;
        let size = a.abs().max(b.abs());
        if ((a >= 5.5 || b <= -5.5) && size * span > 9.) || (size <= 1. && span <= 1.) {
            return Ok(self.value(b)? - self.value(a)?);
        }
        // Avoid coarse meshes which undersample a long chirp.
        if size * span > 48. || (a * b > 0. && span * (a.abs() + b.abs()) > 36.) {
            return Err(Stop::Subdivide);
        }
        let mut gauss = |nodes: &[f64], weights: &[f64]| {
            let order = nodes.len();
            let mut count = 0;
            refine(order, |n| {
                let h = span / n as f64;
                if count + n * order > MAX_EVALUATIONS {
                    return Err(Stop::Subdivide);
                }
                // Outside the small-mesh regime the boundary expansion
                // is no longer accurate. Evaluate the original nodes.
                if n > 1 && size * h <= 1.65 && h <= 0.6 && size * h * h < 0.75 {
                    count += n * order;
                    return self.boundary(a, b, h, order);
                }
                // Reuse only bit-identical abscissas. Both odd rules
                // visit the same centres. A bisection can also land
                // on samples already taken on the parent interval.
                let sample = |x: f64| {
                    let key = x.to_bits();
                    if let Some(&v) = self.samples.borrow().get(&key) {
                        return Some(v);
                    }
                    if !(self.charge)(5) {
                        return None;
                    }
                    let arg = x * x;
                    let result = if self.cosine { arg.cos() } else { arg.sin() };
                    self.samples.borrow_mut().insert(key, result);
                    Some(result)
                };
                stage(&sample, a, b, n, nodes, weights, &mut count)
            })
        };
        let p = gauss(&ABSCISSAS_3, &WEIGHTS_3)?;
        let q = gauss(&ABSCISSAS_5, &WEIGHTS_5)?;
        if is_equal(p, q, STANDARD_PRECISION) {
            Ok(q)
        } else {
            Err(Stop::Subdivide)
        }
    }
}

/// Only used on bounded quadratic phases. Leave long oscillatory
/// intervals to the ordinary subdivision limit and very large angles
/// to the normal argument reduction path.
pub(crate) fn quadratic_area(
    low: f64,
    high: f64,
    cosine: bool,
    charge: impl Fn(u64) -> bool,
) -> Option<f64> {
    if low == high && low.is_finite() {
        return Some(0.);
    }
    let (a, b, sign) = if low <= high {
        (low, high, 1.)
    } else {
        (high, low, -1.)
    };
    let phase = (b * b.abs() - a * a.abs()).abs();
    if !phase.is_finite()
        || phase > 10. * MAX_GAUSS_QUAD_CALLS as f64
        || a.abs().max(b.abs()) > 128.
    {
        return None;
    }
    let mut rule = Rule {
        cosine,
        charge: &charge,
        ends: BTreeMap::new(),
        samples: RefCell::default(),
    };
    let mut stack = vec![(a, b, sign)];
    let mut sum = 0.;
    let mut calls = 0;
    while let Some((l, r, weight)) = stack.pop() {
        calls += 1;
        if calls > MAX_GAUSS_QUAD_CALLS || !charge(1) {
            return Some(f64::NAN);
        }
        match rule.panel(l, r) {
            Ok(value) => sum += weight * value,
            Err(Stop::Exhausted) => return Some(f64::NAN),
            Err(Stop::Subdivide) => {
                let mid = (l + r) / 2.;
                if mid <= l || mid >= r {
                    return Some(f64::NAN);
                }
                if l == -r {
                    stack.push((0., r, weight * 2.));
                } else {
                    stack.push((mid, r, weight));
                    stack.push((l, mid, weight));
                }
            }
        }
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn bounded_sums_follow_the_adaptive_rule_across_changes_of_mesh() {
        let edges = [
            -9., -7.5, -5.50001, -5.5, -4., -3., -2.1, -1., -0.01, 0., 0.9, 1., 1.001, 2.09, 2.1,
            2.999, 3., 4., 5.4999, 5.5, 6., 8.99, 9.,
        ];
        for cosine in [false, true] {
            let f = |x: f64| if cosine { (x * x).cos() } else { (x * x).sin() };
            for a in edges {
                for b in edges {
                    let actual = quadratic_area(a, b, cosine, |_| true).unwrap();
                    let reference = super::super::numeric_integration(&f, a, b);
                    assert!(
                        (actual - reference).abs() <= 1e-9,
                        "{a}..{b}, cosine={cosine}, {actual} vs {reference}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_denied_step_aborts_without_charging_more_samples() {
        for limit in [0, 1, 2, 17, 50, 91, 130, 200] {
            let used = Cell::new(0);
            let area = quadratic_area(-7.9, 8., true, |w| {
                assert!(used.get() <= limit);
                used.set(used.get() + w);
                used.get() <= limit
            });
            assert!(area.unwrap().is_nan());
            assert!(used.get() > limit);
        }
        assert_eq!(quadratic_area(2., 2., true, |_| panic!()), Some(0.));
    }
}
