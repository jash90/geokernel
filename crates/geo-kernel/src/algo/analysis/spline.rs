// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSpline.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{Point, SplineInput};
use crate::expr::IntersectionWork;
use crate::{Construction, Id, Value};

pub(crate) struct Spline {
    knots: Vec<f64>,
    coefficients: Vec<[f64; 2]>,
    stride: usize,
}

/// The runtime exception `AlgoSpline.compute` ends with when the point
/// count it remembered admits a degree its system has no room for. The
/// reference does not catch it in `AlgoSpline` or `AlgoElement.update`: it
/// leaves the update that recomputed the spline. The kernel never indexes
/// out of range; it names the failure instead.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SplineFault {
    /// `ArrayIndexOutOfBoundsException` of `getLinearSystemParametric`: a
    /// one-point list has a system without rows, and an open spline whose
    /// degree is at least two above its point count writes its trailing
    /// degree rows at the negative column `matrix.length - num * degreeValue`.
    IndexOutOfBounds,
    /// `NegativeArraySizeException` of `getLinearSystemParametric`: an
    /// empty list sizes the system `(length - 1) * degreeValue`.
    NegativeArraySize,
}

impl SplineFault {
    /// Where `getLinearSystemParametric` throws for `n` points and the
    /// degree `degree` (at least 3), from the indices alone:
    ///
    /// - `n == 0`: the matrix has `(n - 1) * (degree + 1)` rows, a negative size.
    /// - `n == 1`: the matrix has no rows, and both end conditions write
    ///   to `matrix[0]`.
    /// - open, `n >= 2`: the rows left after the end conditions are
    ///   `degree - 3`, numbered `num = 2..=degree - 2`, and each writes to
    ///   column `(n - 1 - num) * (degree + 1)`: negative once `num >= n`,
    ///   so for `degree >= n + 2`.
    /// - closed, `n >= 2`: the end conditions fill the system exactly and
    ///   every index is in range.
    ///
    /// The index of a store is checked whatever the values are, so
    /// coincident or undefined points do not change the outcome.
    fn of_system(n: usize, degree: usize, closed: bool) -> Option<Self> {
        match n {
            0 => Some(Self::NegativeArraySize),
            1 => Some(Self::IndexOutOfBounds),
            _ if !closed && degree.saturating_sub(2) >= n => Some(Self::IndexOutOfBounds),
            _ => None,
        }
    }
}

impl Spline {
    /// The spline of the list as it is; `Ok(None)` where the reference
    /// leaves the curve without a solution, the exception where it throws.
    pub(super) fn solve(c: &Construction, input: SplineInput) -> Result<Option<Self>, SplineFault> {
        let Some((degree, points)) = Self::system_input(c, input) else {
            return Ok(None);
        };
        // `first.isEqual(last)`: undefined coordinates are not equal.
        let closed = points.first().zip(points.last()).is_some_and(|(a, b)| {
            (a[0] - b[0]).abs() < crate::tol::STANDARD_PRECISION
                && (a[1] - b[1]).abs() < crate::tol::STANDARD_PRECISION
        });
        // The reference builds the whole system before it solves anything,
        // so this precedes the checks of the knots and of the work.
        match SplineFault::of_system(points.len(), degree, closed) {
            Some(fault) => Err(fault),
            None => Ok(Self::solve_system(c, input, degree, &points, closed)),
        }
    }

    fn system_input(c: &Construction, input: SplineInput) -> Option<(usize, Vec<[f64; 2]>)> {
        let list = c.elements(input.points)?;
        // The caller checks the degree against the point count of the last
        // solve; it can exceed the current count.
        let degree = super::spline_degree(c, input).filter(|&degree| degree >= 3)?;
        let points = (0..list.len())
            .map(|i| match list.raw_point(i)?.cartesian() {
                Value::Point { x, y } => Some([x, y]),
                // no inhomogeneous coordinates
                _ => Some([f64::NAN; 2]),
            })
            .collect::<Option<_>>()?;
        Some((degree, points))
    }

    fn solve_system(
        c: &Construction,
        input: SplineInput,
        degree: usize,
        points: &[[f64; 2]],
        closed: bool,
    ) -> Option<Self> {
        let n = points.len();
        let stride = degree + 1;
        let cols = (n - 1).checked_mul(stride)?;
        let work = IntersectionWork::new();
        // A row holds at most two pieces (the closed conditions hold the
        // first and the last), and each entry costs a power of up to the
        // degree: bound both before allocating.
        let entries = cols.checked_mul(2 * stride)?;
        if entries > MAX_ENTRIES || !work.charge((entries as u64).saturating_mul(stride as u64)) {
            return None;
        }
        let mut knots = vec![0.0];
        for pair in points.windows(2) {
            let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
            let length = input.weight.map_or_else(
                || {
                    // The default distance accumulates squared coordinates in a float.
                    let dx2 = (dx * dx) as f32;
                    f64::from((f64::from(dx2) + dy * dy) as f32).sqrt()
                },
                |w| work.sample_system(c, Id(w as usize), dx, &[dy]),
            );
            knots.push(knots.last()? + length);
        }
        let total = *knots.last()?;
        if work.exhausted() {
            return None;
        }
        if total == 0.0 || !total.is_finite() {
            // The knots are quotients by the total: 0 / 0 when all points
            // coincide. The solution of a system with a NaN in it is NaN
            // throughout, and the reference makes a defined curve of it.
            return Some(Self {
                knots: vec![f64::NAN; n],
                coefficients: vec![[f64::NAN; 2]; cols],
                stride,
            });
        }
        if knots.windows(2).any(|pair| pair[1] < pair[0]) {
            // a weight function that is no distance
            return None;
        }
        let lengths = knots.clone();
        knots.iter_mut().for_each(|knot| *knot /= total);

        // The rows of `AlgoSpline.getLinearSystemParametric`, in its order
        // and with its arithmetic: values at both ends of each piece, the
        // derivative conditions at the inner knots from the first
        // derivative down, then the end conditions.
        let mut matrix = vec![Row::default(); cols];
        let mut row = 0;
        for end in 0..=1 {
            for piece in 0..n - 1 {
                let i = piece + end;
                for j in (0..stride).rev() {
                    *matrix[row].slot(piece * stride + stride - j - 1) = pow(knots[i], j as i32);
                }
                matrix[row].rhs = points[i];
                row += 1;
            }
        }
        for derivative in (1..stride - 1).rev() {
            for (piece, &knot) in knots[1..n - 1].iter().enumerate() {
                for k in 0..stride {
                    let value = coefficient(stride, k, derivative, knot);
                    *matrix[row].slot(piece * stride + k) = value;
                    *matrix[row].slot((piece + 1) * stride + k) = -value;
                }
                row += 1;
            }
        }
        let last = cols - stride;
        if closed {
            for derivative in (1..stride - 1).rev() {
                for k in 0..stride {
                    *matrix[row].slot(k) = coefficient(stride, k, derivative, 0.0);
                    *matrix[row].slot(last + k) = -coefficient(stride, k, derivative, 1.0);
                }
                row += 1;
            }
            // `getLinearSystemParametric` skips one row after the closed
            // conditions, past the end of the system.
            row += 1;
        } else {
            *matrix[row].slot(0) = 0.0;
            *matrix[row].slot(1) = fact(degree - 1);
            row += 1;
            *matrix[row].slot(last) = fact(degree);
            *matrix[row].slot(last + 1) = fact(degree - 1);
            row += 1;
        }
        for (i, row) in matrix[row.min(cols)..].iter_mut().enumerate() {
            let num = i + 2;
            // in range by `SplineFault::of_system`; checked all the same
            let piece = n.checked_sub(num + 1)?;
            *row.slot(piece * stride) = fact(degree) * lengths[num - 1] / total;
            *row.slot(piece * stride + 1) = fact(degree - 1);
        }
        let coefficients = eliminate(matrix, cols, &work)?;
        Some(Self {
            knots,
            coefficients,
            stride,
        })
    }

    pub(in crate::algo) fn pieces(&self) -> impl Iterator<Item = (f64, f64, &[[f64; 2]])> {
        self.knots.windows(2).enumerate().map(|(piece, interval)| {
            let start = piece * self.stride;
            (
                interval[0],
                interval[1],
                &self.coefficients[start..start + self.stride],
            )
        })
    }

    pub(crate) fn sample(&self, t: f64, derivative: usize) -> Point {
        let piece = self
            .knots
            .partition_point(|&knot| knot <= t)
            .saturating_sub(1)
            .min(self.knots.len() - 2);
        let row = &self.coefficients[piece * self.stride..(piece + 1) * self.stride];
        if derivative == 0 {
            // The piece as `AlgoSpline.compute` writes it: the terms
            // `c * t^j` added from the highest power, a constant term
            // within `MAX_PRECISION` of zero left out.
            let terms = row
                .iter()
                .enumerate()
                .map(|(i, &pair)| (self.stride - 1 - i, pair));
            let [x, y] = terms.fold([0.0; 2], |sum, (power, pair)| {
                let t_power = crate::expr::math::my_pow(t, power as f64);
                [0, 1].map(|axis| {
                    let coeff = pair[axis];
                    let negligible = power == 0
                        && -crate::tol::MAX_PRECISION < coeff
                        && coeff < crate::tol::MAX_PRECISION;
                    if negligible {
                        sum[axis]
                    } else {
                        sum[axis] + coeff * t_power
                    }
                })
            });
            return (x, y);
        }
        let [x, y] = row
            .iter()
            .enumerate()
            .take(self.stride.saturating_sub(derivative))
            .fold([0.0; 2], |[x, y], (i, [a, b])| {
                let f = factor(self.stride - 1 - i, derivative);
                [x * t + f * a, y * t + f * b]
            });
        (x, y)
    }
}

/// `AlgoSpline.fact`: the factorial in a 32-bit integer, which wraps from
/// 13! on, returned as a `float`.
fn fact(n: usize) -> f64 {
    let product = (2..=n).fold(1_i32, |f, j| f.wrapping_mul(j as i32));
    f64::from(product as f32)
}

fn factor(power: usize, derivative: usize) -> f64 {
    (0..derivative).fold(1.0, |f, k| f * (power - k) as f64)
}

/// `Math.pow` for the integer powers of the system, correctly rounded:
/// the product is carried as an unevaluated sum of two doubles (exact
/// products by fused multiply-add) and rounded once. Java's `Math.pow`
/// is only specified within one ulp; `x * x` is exact rounding for the
/// square.
///
/// The reference data is recorded on Linux x86_64, where HotSpot's libm stub
/// gives this result for all but about one in 2,000 of the arguments in
/// `[0, 1)`. `StrictMath.pow` (fdlibm, `java_pow`), which HotSpot runs on
/// arm64, is off by one ulp for one in ten. The last bit decides whether a
/// rank-deficient system has a solution: `AlgoSpline` solves an open spline
/// of degree 5 on 4 points, which only a stale point count admits, when a
/// repeated row leaves a rounding residue, and leaves it undefined when the
/// row cancels.
fn pow(t: f64, power: i32) -> f64 {
    match power {
        0 => 1.0,
        1 => t,
        2 => t * t,
        _ if power < 0 || !t.is_finite() => t.powf(f64::from(power)),
        _ => {
            let (mut hi, mut lo) = (t, 0.0_f64);
            for _ in 1..power {
                let product = hi * t;
                let error = hi.mul_add(t, -product);
                lo = lo.mul_add(t, error);
                hi = product;
            }
            let sum = hi + lo;
            if sum.is_finite() {
                sum
            } else {
                t.powf(f64::from(power))
            }
        }
    }
}

/// `AlgoSpline.calcCoeff`: the derivative condition's entry of column `k`
/// of a piece. It keeps the power `t^(exp - 1)` for every derivative order,
/// which scales the homogeneous row by a power of the knot.
fn coefficient(stride: usize, k: usize, derivative: usize, t: f64) -> f64 {
    let mut exp = (stride - k - 1) as i32;
    if exp == 0 {
        return 0.0;
    }
    let mut coeff = pow(t, exp - 1);
    for _ in derivative + 1..stride {
        coeff *= f64::from(exp);
        exp -= 1;
    }
    coeff
}

/// Bound on the stored entries of the system, about 32 MB.
const MAX_ENTRIES: usize = 1 << 22;

/// One row of the spline system: the entries from column `lo` on, the
/// columns past them are zero, and the two right-hand sides.
#[derive(Clone, Default)]
struct Row {
    lo: usize,
    values: Vec<f64>,
    rhs: [f64; 2],
}

impl Row {
    fn hi(&self) -> usize {
        self.lo + self.values.len()
    }

    fn get(&self, col: usize) -> f64 {
        col.checked_sub(self.lo)
            .and_then(|k| self.values.get(k))
            .copied()
            .unwrap_or(0.0)
    }

    /// The entry of `col`, widening the stored range with zeros.
    fn slot(&mut self, col: usize) -> &mut f64 {
        if self.values.is_empty() {
            self.lo = col;
        } else if col < self.lo {
            let mut values = vec![0.0; self.lo - col];
            values.append(&mut self.values);
            self.values = values;
            self.lo = col;
        }
        let k = col - self.lo;
        if k >= self.values.len() {
            self.values.resize(k + 1, 0.0);
        }
        &mut self.values[k]
    }

    /// Drops the leading zero entries, which never take part in a step.
    fn trim(&mut self) {
        let zeros = self.values.iter().take_while(|&&v| v == 0.0).count();
        self.values.drain(..zeros);
        self.lo = if self.values.is_empty() {
            usize::MAX
        } else {
            self.lo + zeros
        };
    }
}

/// `AlgoSpline.getSystemSolution` on the sparse rows, with the same
/// operations on every nonzero entry, so the results are bit-identical
/// while the work follows the band of the system.
///
/// For each column the reference sorts the remaining rows by the magnitude
/// of their entry with a selection sort (swapping whenever a later row is
/// strictly larger), takes the first row as the pivot and eliminates the
/// rows below in their new order, rescaling the pivot row by each
/// multiplier before subtracting it. Only rows with a nonzero entry in the
/// column take part in a swap or an elimination. A column without one is
/// passed over: the row at its position is left as it is and gives 0 / 0 or
/// an infinity, which the substitution carries to the unknowns before it.
/// Only a last row of zeros leaves the system without a solution; rounding
/// residues in the columns it was eliminated from count too. The work and
/// the stored entries are bounded; past either bound there is no solution.
fn eliminate(mut rows: Vec<Row>, n: usize, work: &IntersectionWork) -> Option<Vec<[f64; 2]>> {
    let mut stored = 0usize;
    // Rows by the column of their first nonzero entry.
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (r, row) in rows.iter_mut().enumerate() {
        row.trim();
        stored += row.values.len();
        if row.lo < n {
            buckets[row.lo].push(r);
        }
    }
    // `at[p]` is the row at position `p`, `position[r]` the position of row `r`.
    let mut position: Vec<usize> = (0..n).collect();
    let mut at: Vec<usize> = (0..n).collect();
    let mut residue_in_last_row = false;
    for i in 0..n {
        let candidates = std::mem::take(&mut buckets[i]);
        let k = candidates.len() as u64;
        if !work.charge(k * k + 1) {
            return None;
        }
        if candidates.is_empty() {
            let passed = at[i];
            if let Some(bucket) = buckets.get_mut(rows[passed].lo) {
                bucket.retain(|&r| r != passed);
            }
            continue;
        }
        let key = |r: usize, rows: &[Row]| rows[r].get(i).abs();
        // The selection sort over positions i.., restricted to the
        // positions that hold a nonzero key: a zero key never displaces
        // anything, and a pass whose position ends with a zero key leaves
        // no nonzero key behind it.
        let mut nonzero: Vec<usize> = candidates.iter().map(|&r| position[r]).collect();
        nonzero.sort_unstable();
        let mut pass = i;
        while nonzero.last().is_some_and(|&p| p > pass) {
            let mut current = at[pass];
            let mut current_key = if nonzero.binary_search(&pass).is_ok() {
                key(current, &rows)
            } else {
                0.0
            };
            let mut j = nonzero.partition_point(|&p| p <= pass);
            while j < nonzero.len() {
                let q = nonzero[j];
                let other = at[q];
                let other_key = key(other, &rows);
                if current_key < other_key {
                    at[pass] = other;
                    at[q] = current;
                    position[other] = pass;
                    position[current] = q;
                    if current_key == 0.0 {
                        // the zero key moves to q, the pass position gains a nonzero key
                        nonzero.remove(j);
                        let at_pass = nonzero.partition_point(|&p| p < pass);
                        nonzero.insert(at_pass, pass);
                    }
                    current = other;
                    current_key = other_key;
                }
                j += 1;
            }
            if current_key == 0.0 {
                break;
            }
            pass += 1;
        }
        let pivot = at[i];
        let mut targets: Vec<usize> = candidates.into_iter().filter(|&r| r != pivot).collect();
        targets.sort_unstable_by_key(|&r| position[r]);
        let mut pivot_row = std::mem::take(&mut rows[pivot]);
        let span = pivot_row.hi() - i;
        for r in targets {
            if !work.charge(2 * span as u64 + 4) {
                return None;
            }
            let row = &mut rows[r];
            let value = row.get(i) / pivot_row.values[0];
            pivot_row.values.iter_mut().for_each(|p| *p *= value);
            pivot_row.rhs.iter_mut().for_each(|p| *p *= value);
            let before = row.values.len();
            if pivot_row.hi() > row.hi() {
                *row.slot(pivot_row.hi() - 1) += 0.0;
            }
            stored += row.values.len() - before;
            if stored > MAX_ENTRIES {
                return None;
            }
            for (value, p) in row.values.iter_mut().zip(&pivot_row.values) {
                *value -= p;
            }
            for (value, p) in row.rhs.iter_mut().zip(pivot_row.rhs) {
                *value -= p;
            }
            // Column i keeps a rounding residue, which no step reads again.
            let residue = row.values.remove(0);
            residue_in_last_row |= position[r] == n - 1 && residue != 0.0;
            row.lo += 1;
            let before = row.values.len();
            row.trim();
            stored -= before - row.values.len();
            if row.lo < n {
                buckets[row.lo].push(r);
            }
        }
        rows[pivot] = pivot_row;
    }
    if rows[at[n - 1]].get(n - 1) == 0.0 && !residue_in_last_row {
        return None;
    }
    let mut out = vec![[0.0; 2]; n];
    // The end of the unknowns that are not finite, for either right-hand side.
    let mut undefined_end = [0; 2];
    for i in (0..n).rev() {
        let row = &rows[at[i]];
        // the row of a column that was passed over can be empty
        let end = if row.values.is_empty() {
            i + 1
        } else {
            row.hi()
        };
        if !work.charge((end - i) as u64) {
            return None;
        }
        // The reference sums the known terms from the last column down.
        let mut buffer = [0.0; 2];
        for col in (i + 1..end).rev() {
            let a = row.get(col);
            buffer[0] += out[col][0] * a;
            buffer[1] += out[col][1] * a;
        }
        for axis in 0..2 {
            // Its sum has a term for every later column, and zero times a
            // value that is not finite is NaN.
            if undefined_end[axis] > end {
                buffer[axis] = f64::NAN;
            }
            out[i][axis] = (row.rhs[axis] - buffer[axis]) / row.get(i);
            if !out[i][axis].is_finite() {
                undefined_end[axis] = undefined_end[axis].max(i + 1);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use crate::{script, Construction, Value};
    use std::time::{Duration, Instant};

    fn run(lines: &[&str]) -> Construction {
        let mut c = Construction::new();
        for line in lines {
            script::exec(&mut c, line).unwrap();
        }
        c
    }

    fn defined(c: &Construction, label: &str) -> bool {
        !matches!(c.value(c.id(label).unwrap()), Value::Undefined)
    }

    #[test]
    fn long_systems_stay_inside_the_work_bound() {
        // A high degree makes the system dense: it is refused or solved
        // within the bound, never left running.
        for (n, degree) in [(300, 300), (2000, 3), (60, 60), (5000, 4)] {
            let start = Instant::now();
            let c = run(&[
                &format!("n = {n}"),
                &format!("s = Spline(Sequence((k, Mod(k^2, 7)), k, 1, n), {degree})"),
            ]);
            let _ = defined(&c, "s");
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{n} points, degree {degree}"
            );
        }
        let c = run(&[
            "n = 2000",
            "s = Spline(Sequence((k, Mod(k^2, 7)), k, 1, n))",
        ]);
        assert!(defined(&c, "s"));
    }

    #[test]
    fn the_degree_check_reads_the_last_accepted_point_count() {
        let mut c = run(&["n = 4", "s = Spline(Sequence((k, Mod(k, 3)), k, 1, n))"]);
        let n = c.id("n").unwrap();
        let mut seen = Vec::new();
        for value in [2.0, 1.0, 4.0] {
            c.set_number(n, value).unwrap();
            seen.push(defined(&c, "s"));
        }
        assert_eq!(seen, [true, false, false]);
        // a new object starts from its own list
        script::exec(&mut c, "t = Spline(Sequence((k, Mod(k, 3)), k, 1, n))").unwrap();
        assert!(defined(&c, "t"));
    }
}

/// The exceptions of `AlgoSpline.compute` after its list changed size:
/// the curve stays as its previous `compute` left it, and
/// `Construction::spline_fault` names the exception. The next update finds
/// the resized array and refuses the degree.
#[cfg(test)]
mod fault_tests {
    use super::SplineFault;
    use crate::{script, Construction, Value};

    const POINTS: &str = "Sequence((k, Mod(k^2, 7)), k, 1, n)";

    fn run(lines: &[&str]) -> Construction {
        let mut c = Construction::new();
        for line in lines {
            script::exec(&mut c, line).unwrap();
        }
        c
    }

    fn defined(c: &Construction, label: &str) -> bool {
        !matches!(c.value(c.id(label).unwrap()), Value::Undefined)
    }

    fn fault(c: &Construction, label: &str) -> Option<SplineFault> {
        c.spline_fault(c.id(label).unwrap())
    }

    /// The point of the curve at `t`; `None` for an undefined curve.
    fn sample(c: &Construction, label: &str, t: f64) -> Option<(f64, f64)> {
        c.curve_sample(c.id(label).unwrap(), t)
    }

    fn set(c: &mut Construction, label: &str, value: f64) {
        let id = c.id(label).unwrap();
        c.set_number(id, value).unwrap();
    }

    #[test]
    fn the_indices_of_the_reference_system() {
        use SplineFault::{IndexOutOfBounds, NegativeArraySize};
        let of = SplineFault::of_system;
        // (length - 1) * degreeValue rows
        assert_eq!(of(0, 3, false), Some(NegativeArraySize));
        // no row for either end condition
        assert_eq!(of(1, 3, true), Some(IndexOutOfBounds));
        assert_eq!(of(1, 3, false), Some(IndexOutOfBounds));
        // degree n + 1 fills the open system exactly, n + 2 leaves the
        // row num = n at column -(degree + 1)
        assert_eq!(of(2, 3, false), None);
        assert_eq!(of(2, 4, false), Some(IndexOutOfBounds));
        assert_eq!(of(3, 4, false), None);
        assert_eq!(of(3, 5, false), Some(IndexOutOfBounds));
        assert_eq!(of(3, usize::MAX, false), Some(IndexOutOfBounds));
        // the closed end conditions take every remaining row
        assert_eq!(of(3, 5, true), None);
        assert_eq!(of(2, 300, true), None);
        // accepted solves
        assert_eq!(of(4, 3, false), None);
        assert_eq!(of(6, 6, false), None);
    }

    #[test]
    fn shrinking_to_one_point_fails_and_growing_back_is_plainly_undefined() {
        let mut c = run(&["n = 4", &format!("s = Spline({POINTS})")]);
        assert!(defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
        let before = sample(&c, "s", 0.35);
        assert!(before.is_some());
        // the remembered four points admit degree 3; one point has no system
        set(&mut c, "n", 1.0);
        // the throw leaves the curve of four points in place
        assert!(defined(&c, "s"));
        assert_eq!(sample(&c, "s", 0.35), before);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        // the array was resized before the throw: one point is remembered
        // now, the degree check refuses and nothing is thrown
        set(&mut c, "n", 4.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
        // a number is no spline
        assert_eq!(fault(&c, "n"), None);
    }

    #[test]
    fn shrinking_to_an_empty_list_fails_on_the_size() {
        let mut c = run(&["n = 4", &format!("s = Spline({POINTS})")]);
        let before = sample(&c, "s", 0.35);
        assert!(before.is_some());
        set(&mut c, "n", 0.0);
        // the throw leaves the curve of four points in place
        assert!(defined(&c, "s"));
        assert_eq!(sample(&c, "s", 0.35), before);
        assert_eq!(fault(&c, "s"), Some(SplineFault::NegativeArraySize));
        set(&mut c, "n", 4.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
    }

    #[test]
    fn a_stale_count_admits_an_oversized_degree() {
        // six remembered points admit degree 5 on three: two above the count
        let mut c = run(&["n = 6", &format!("s = Spline({POINTS}, 5)")]);
        assert_eq!(fault(&c, "s"), None);
        let before = sample(&c, "s", 0.35);
        assert!(before.is_some());
        set(&mut c, "n", 3.0);
        // the throw leaves the curve of six points in place
        assert!(defined(&c, "s"));
        assert_eq!(sample(&c, "s", 0.35), before);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        // growing again: three points are remembered, degree 5 is refused
        set(&mut c, "n", 6.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);

        // degree n + 1 still has a row for every condition: no exception
        let mut c = run(&["n = 6", &format!("s = Spline({POINTS}, 5)")]);
        set(&mut c, "n", 4.0);
        assert_eq!(fault(&c, "s"), None);
        // and the count of four it leaves refuses degree 5 on three points
        set(&mut c, "n", 3.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
    }

    #[test]
    fn a_closed_list_has_no_extra_degree_rows() {
        // the first and the last point coincide for every n
        let mut c = run(&[
            "n = 7",
            "s = Spline(Sequence((Mod(k, n - 1), Mod(k, n - 1)^2), k, 1, n), 5)",
        ]);
        assert_eq!(fault(&c, "s"), None);
        set(&mut c, "n", 3.0);
        assert_eq!(fault(&c, "s"), None);
    }

    #[test]
    fn a_degree_that_fits_again_clears_the_failure() {
        let mut c = run(&["n = 6", "d = 5", &format!("s = Spline({POINTS}, d)")]);
        set(&mut c, "n", 3.0);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        // three points are remembered and degree 3 passes the check
        set(&mut c, "d", 3.0);
        assert_eq!(fault(&c, "s"), None);
        assert!(defined(&c, "s"));
        let s = c.id("s").unwrap();
        assert!(c
            .curve_sample(s, 0.5)
            .is_some_and(|(x, y)| x.is_finite() && y.is_finite()));
    }

    /// `CmdSpline` checks the degree it is given
    /// (`funcrest-splinefault-046` to `-048`).
    #[test]
    fn a_command_with_a_degree_needs_that_many_points() {
        let refused = |c: &mut Construction, line: &str, argument: &str| {
            let error = script::exec(c, line).unwrap_err();
            let expected = format!("illegal argument `{argument}`");
            assert!(error.ends_with(&expected), "{line}: {error}");
        };
        let mut c = run(&[
            "n = 4",
            "d = 5",
            &format!("l0 = {POINTS}"),
            "s = Spline(l0)",
        ]);
        for (line, argument) in [
            ("t = Spline(l0, d)", "d"),
            ("t = Spline(l0, 2)", "2"),
            ("t = Spline(l0, 5, x + y)", "5"),
            ("t = Spline(l0, ?)", "?"),
            ("t = Length(Spline(l0, d), 0, 1)", "d"),
        ] {
            refused(&mut c, line, argument);
            assert!(c.id("t").is_none(), "{line}");
        }
        script::exec(&mut c, "t = Spline(l0, d - 1)").unwrap();
        assert!(defined(&c, "t"));
        // the refused line leaves the spline with its last solution
        set(&mut c, "n", 1.0);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        refused(&mut c, "s = Spline(l0, 3)", "3");
        assert!(defined(&c, "s"));
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        // a list alone is not checked
        script::exec(&mut c, "r = Spline(l0)").unwrap();
        assert!(!defined(&c, "r"));
        set(&mut c, "n", 4.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
        // a replay makes the spline whose list shrank since
        let saved = "n = 3\nd = 5\ns = Spline(Sequence((k, k^2), k, 1, n), d)";
        let c = script::load(saved).unwrap();
        assert!(!defined(&c, "s"));
    }

    #[test]
    fn a_rollback_drops_the_count_of_a_removed_spline() {
        let mut c = run(&["n = 4", &format!("l0 = {POINTS}"), "s = Spline(l0)"]);
        let checkpoint = c.checkpoint();
        script::exec(&mut c, "t = Spline(l0)").unwrap();
        assert!(defined(&c, "t"));
        assert!(c.rollback(checkpoint).is_ok());
        assert!(c.id("t").is_none());
        set(&mut c, "n", 1.0);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        // a spline at the index of the removed one is a new object: it
        // remembers one point, not the four of its predecessor
        script::exec(&mut c, "t = Spline(l0)").unwrap();
        assert!(!defined(&c, "t"));
        assert_eq!(fault(&c, "t"), None);
    }

    const LOCUS: [&str; 5] = [
        "l0 = Sequence((k, k), k, 1, a)",
        "s = Spline(l0)",
        "P = Point(s, 0.5)",
        "O = (0, 0)",
        "Q = Midpoint(P, O)",
    ];

    /// A locus samples its own copy of the construction, here past `a = 1`
    /// with the four points the copy starts with. The command ends with the
    /// exception and makes nothing; the live spline is not touched
    /// (`funcrest-splinefault-028`).
    #[test]
    fn a_locus_whose_copy_throws_is_refused() {
        let mut c = run(&["a = 4"]);
        let a = c.id("a").unwrap();
        c.restore_slider_bounds(a, [Some("1"), Some("4")]).unwrap();
        for line in LOCUS {
            script::exec(&mut c, line).unwrap();
        }
        let before = sample(&c, "s", 0.35);
        let count = c.len();
        assert!(script::exec(&mut c, "l = Locus(Q, a)").is_err());
        assert_eq!((c.id("l"), c.len()), (None, count));
        assert_eq!(sample(&c, "s", 0.35), before);
        assert_eq!(fault(&c, "s"), None);
        set(&mut c, "a", 3.0);
        assert!(defined(&c, "s"));
        assert_eq!(c.update_fault(a), None);
    }

    /// The samples of a locus that exists end the update there: the spline
    /// before it is updated, and what comes after the locus is not
    /// (`funcrest-splinefault-029`).
    #[test]
    fn a_locus_whose_copy_throws_ends_the_update() {
        let mut c = run(&["a = 3", "m = 0"]);
        let [a, m] = ["a", "m"].map(|label| c.id(label).unwrap());
        c.restore_slider_bounds(a, [Some("3"), Some("5")]).unwrap();
        script::exec(&mut c, "l0 = Sequence((k, k^2), k, 1, a - m)").unwrap();
        for line in &LOCUS[1..] {
            script::exec(&mut c, line).unwrap();
        }
        script::exec(&mut c, "l = Locus(Q, a)").unwrap();
        script::exec(&mut c, "w = 3 m").unwrap();
        let w = c.id("w").unwrap();
        c.set_number(a, 5.0).unwrap();
        assert_eq!(c.update_fault(a), None);
        // three points are left, and one where the locus starts
        c.set_number(m, 2.0).unwrap();
        assert_eq!(c.update_fault(m), Some(SplineFault::IndexOutOfBounds));
        assert_eq!(c.update_ended_at(&[m]), c.id("l"));
        assert!(defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
        assert_eq!(c.value(w), Value::Number(0.0));
        // the copy remembers one point now and refuses the degree
        c.set_number(m, 2.0).unwrap();
        assert_eq!(c.update_fault(m), None);
        assert_eq!(c.value(w), Value::Number(6.0));
    }

    /// The points of the measurement at the pin, `(t, Mod(t, 3))` for
    /// `t = 1..n`, with the sequence variable the other tests use.
    const MEASURED: &str = "Sequence((k, Mod(k, 3)), k, 1, n)";
    /// `evaluateCurve(0.35)` of the degree 5 spline of six of them.
    const MEASURED_AT: (f64, f64) = (2.645909332272291, 0.008564403629547801);

    fn near(found: Option<(f64, f64)>, expected: (f64, f64)) -> bool {
        found.is_some_and(|(x, y)| (x - expected.0).abs() < 1e-9 && (y - expected.1).abs() < 1e-9)
    }

    /// The measurement: `n = 6`, `s = Spline(..., 5)`, `SetValue(n, 3)`
    /// throws while `n` becomes 3 and `s` keeps its exact solution;
    /// `SetValue(n, 6)` then clears the error and leaves `s` undefined.
    #[test]
    fn a_throw_keeps_the_previous_solution_until_the_next_update() {
        let mut c = run(&["n = 6", &format!("s = Spline({MEASURED}, 5)")]);
        let before = sample(&c, "s", 0.35);
        assert!(near(before, MEASURED_AT), "{before:?}");
        let n = c.id("n").unwrap();
        assert_eq!(c.update_fault(n), None);
        // the set itself succeeds: the number is updated before the throw
        assert!(c.set_number(n, 3.0).is_ok());
        assert_eq!(c.value(n), Value::Number(3.0));
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        assert_eq!(c.update_fault(n), Some(SplineFault::IndexOutOfBounds));
        assert!(defined(&c, "s"));
        // bit for bit the solution of six points, not one of three
        assert_eq!(sample(&c, "s", 0.35), before);
        // it still ends at the sixth point, past the three of the list
        assert!(sample(&c, "s", 1.0).is_some_and(|(x, _)| x > 5.0));
        // the previous count guard: three points are remembered
        set(&mut c, "n", 6.0);
        assert_eq!(fault(&c, "s"), None);
        assert_eq!(c.update_fault(n), None);
        assert!(!defined(&c, "s"));
        assert_eq!(sample(&c, "s", 0.35), None);
    }

    #[test]
    fn every_kind_of_throw_keeps_the_previous_solution() {
        use SplineFault::{IndexOutOfBounds, NegativeArraySize};
        for (degree, target, expected) in [
            (5, 0.0, NegativeArraySize),
            (3, 0.0, NegativeArraySize),
            (3, 1.0, IndexOutOfBounds),
            (6, 1.0, IndexOutOfBounds),
            (5, 3.0, IndexOutOfBounds),
            (6, 4.0, IndexOutOfBounds),
        ] {
            let case = format!("degree {degree}, n = {target}");
            let mut c = run(&["n = 6", &format!("s = Spline({MEASURED}, {degree})")]);
            let before = [0.0, 0.35, 0.8, 1.0].map(|t| sample(&c, "s", t));
            assert!(before.iter().all(Option::is_some), "{case}");
            set(&mut c, "n", target);
            assert_eq!(fault(&c, "s"), Some(expected), "{case}");
            assert!(defined(&c, "s"), "{case}");
            assert_eq!(
                [0.0, 0.35, 0.8, 1.0].map(|t| sample(&c, "s", t)),
                before,
                "{case}"
            );
            // the resized array refuses the degree: undefined, no throw
            set(&mut c, "n", 6.0);
            assert_eq!(fault(&c, "s"), None, "{case}");
            assert!(!defined(&c, "s"), "{case}");
            assert_eq!(sample(&c, "s", 0.35), None, "{case}");
        }
    }

    /// The measurement (`funcrest-splinefault-007`): six remembered points
    /// admit degree 5 on four. The open system has a row for every condition,
    /// so nothing is thrown, but one of them repeats: the reference has a
    /// solution when the elimination leaves a rounding residue in that row
    /// and none when the row cancels (see `pow`). On Linux x86_64 it cancels
    /// for `Mod(k, 3)` and leaves a residue for `Mod(k^2, 7)`. Four points
    /// are remembered then, so the next update refuses degree 5.
    #[test]
    fn a_stale_count_solves_degree_five_on_four_points_by_its_rounding() {
        let mut c = run(&[
            "n = 6",
            &format!("s = Spline({MEASURED}, 5)"),
            &format!("t = Spline({POINTS}, 5)"),
        ]);
        let six = [sample(&c, "s", 0.35), sample(&c, "t", 0.35)];
        assert!(near(six[0], MEASURED_AT), "{six:?}");
        assert!(six[1].is_some());

        set(&mut c, "n", 4.0);
        assert_eq!([fault(&c, "s"), fault(&c, "t")], [None; 2]);
        assert!(!defined(&c, "s"));
        assert!(defined(&c, "t"));
        let four = sample(&c, "t", 0.35);
        assert!(
            near(four, (1.8075575307344367, 4.460480776587765)),
            "{four:?}"
        );
        // it interpolates the list as it is now: (1, 1) to (4, 2)
        let ends = [sample(&c, "t", 0.0), sample(&c, "t", 1.0)];
        assert!(near(ends[0], (1.0, 1.0)), "{ends:?}");
        assert!(near(ends[1], (4.0, 2.0)), "{ends:?}");

        set(&mut c, "n", 6.0);
        assert_eq!([fault(&c, "s"), fault(&c, "t")], [None; 2]);
        assert!(!defined(&c, "s") && !defined(&c, "t"));
        assert_eq!(sample(&c, "t", 0.35), None);
    }

    /// The entries of the system are `Math.pow` of the JVM that recorded the
    /// reference data (HotSpot 17 on Linux x86_64), correctly rounded.
    /// `StrictMath.pow` (`java_pow`) is off by one unit there.
    #[test]
    fn the_system_powers_are_those_of_the_recording_jvm() {
        for (t, power, recorded) in [
            (0.5811388300841898, 3, 0.19626356546304327),
            (0.1396203899719368, 3, 0.0027217393992314764),
            (0.6396203899719368, 5, 0.10705611996356863),
            (0.31622776601683794, 4, 0.01),
            (0.5811388300841898, 7, 0.022385111571280657),
            (0.08444791025937733, 5, 4.2948157306430615e-6),
        ] {
            assert_eq!(super::pow(t, power), recorded, "{t}^{power}");
            let strict = crate::expr::math::java_pow(t, f64::from(power));
            assert_ne!(strict, recorded, "{t}^{power}");
            assert!((strict - recorded).abs() <= f64::EPSILON * recorded);
        }
        for t in [0.0, 0.1, 1.0 / 3.0, 0.7, 1.0] {
            assert_eq!(super::pow(t, 0), 1.0);
            assert_eq!(super::pow(t, 1), t);
            assert_eq!(super::pow(t, 2), t * t);
        }
        assert_eq!(super::pow(0.0, 5), 0.0);
        assert_eq!(super::pow(1.0, 5), 1.0);
    }

    /// A count below the degree after an accepted solve: the reference's
    /// next `compute` refuses the degree, also when the list keeps its value
    /// (`funcrest-splinefault-024`). An update that does not reach the spline
    /// leaves it.
    #[test]
    fn the_next_update_refuses_a_degree_above_the_count_of_the_last_solve() {
        let mut c = run(&["n = 6", "m = 1", &format!("s = Spline({MEASURED})")]);
        set(&mut c, "n", 2.0);
        let two = sample(&c, "s", 0.35);
        assert!(near(two, (1.35, 1.35)), "{two:?}");
        set(&mut c, "m", 1.0);
        set(&mut c, "m", 2.0);
        assert_eq!(sample(&c, "s", 0.35), two);
        set(&mut c, "n", 2.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
    }

    /// The exception ends the update: what comes after the spline keeps its
    /// value until the next update that reaches it
    /// (`funcrest-splinefault-001` and `-012`).
    #[test]
    fn a_throw_ends_the_update_of_the_objects_after_the_spline() {
        let number = |c: &Construction, label: &str| match c.value(c.id(label).unwrap()) {
            Value::Number(v) => v,
            other => panic!("{label}: {other:?}"),
        };
        let mut c = run(&[
            "n = 6",
            "m = 1",
            "q = 2 n",
            &format!("s = Spline({MEASURED}, 5)"),
            "u = 2 n",
            "w = u + 1",
            "h = n + m",
        ]);
        let values = |c: &Construction| ["q", "u", "w", "h"].map(|label| number(c, label));
        set(&mut c, "n", 3.0);
        assert_eq!(values(&c), [6.0, 12.0, 13.0, 7.0]);
        let (n, m) = (c.id("n").unwrap(), c.id("m").unwrap());
        let s = c.id("s").unwrap();
        assert_eq!(c.update_ended_at(&[n]), Some(s));
        assert_eq!(c.update_ended_at(&[m]), None);
        // `h` reads both numbers, `u` only the one whose update ended
        set(&mut c, "m", 2.0);
        assert_eq!(values(&c), [6.0, 12.0, 13.0, 5.0]);
        assert!(defined(&c, "s"));
        // the same value again reaches everything below `n`
        set(&mut c, "n", 3.0);
        assert_eq!(values(&c), [6.0, 6.0, 7.0, 5.0]);
        assert!(!defined(&c, "s"));
        assert!(!c.same_value_update_recomputes(n));
    }

    /// The reference makes new algorithms when it reads its file again (an
    /// undo): every spline has the count of its list, and nothing is stale.
    #[test]
    fn a_reload_makes_the_splines_anew() {
        let mut c = run(&["n = 6", &format!("s = Spline({MEASURED})"), "u = 2 n"]);
        assert!(!c.reset_distribution_caches());
        set(&mut c, "n", 1.0);
        assert!(c.reset_distribution_caches());
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
        assert_eq!(c.value(c.id("u").unwrap()), Value::Number(2.0));
        set(&mut c, "n", 6.0);
        assert!(!defined(&c, "s"));
        // one point is remembered; a new spline of the six has a solution
        assert!(c.reset_distribution_caches());
        assert!(defined(&c, "s"));
        assert!(!c.reset_distribution_caches());
    }

    /// Points in one place have a total length of zero: the knots are 0 / 0
    /// and the curve is defined with NaN everywhere
    /// (`funcrest-splinefault-026` and `-027`). One pair in the same place
    /// leaves the system without a solution.
    #[test]
    fn points_in_one_place_make_a_defined_curve_without_values() {
        let mut c = run(&[
            "a = 1",
            "s = Spline({(1, 2), (1, a + 1), (a, 2)})",
            "t = Spline({(1, 2), (1, a + 1), (a, 2), (0, 0)}, 4)",
        ]);
        let nan = |c: &Construction, label: &str| {
            sample(c, label, 0.35).is_none_or(|(x, y)| x.is_nan() && y.is_nan())
        };
        assert!(defined(&c, "s") && nan(&c, "s"));
        assert!(!defined(&c, "t"));
        set(&mut c, "a", 2.0);
        assert!(defined(&c, "s") && !nan(&c, "s"));
        assert!(defined(&c, "t") && !nan(&c, "t"));
        set(&mut c, "a", 1.0);
        assert!(defined(&c, "s") && nan(&c, "s"));
        assert!(!defined(&c, "t"));
    }

    /// A `compute` that returns normally writes its result as before:
    /// degree 3 on two points is a new solution, and the count of two it
    /// leaves refuses degree 3 on six.
    #[test]
    fn an_update_that_does_not_throw_replaces_the_solution() {
        let mut c = run(&["n = 6", &format!("s = Spline({MEASURED}, 3)")]);
        let before = sample(&c, "s", 0.35);
        assert!(before.is_some());
        set(&mut c, "n", 2.0);
        assert_eq!(fault(&c, "s"), None);
        assert!(defined(&c, "s"));
        let after = sample(&c, "s", 0.35);
        assert!(near(after, (1.35, 1.35)), "{after:?}");
        assert_ne!(after, before);
        set(&mut c, "n", 6.0);
        assert_eq!(fault(&c, "s"), None);
        assert!(!defined(&c, "s"));
    }

    /// An undefined spline that throws stays undefined: the throw keeps
    /// the state of the previous `compute`, whichever it was.
    #[test]
    fn a_throw_on_an_undefined_spline_leaves_it_undefined() {
        let mut c = run(&["n = 6", "d = 5", &format!("s = Spline({MEASURED}, d)")]);
        // seven is past the six remembered points: refused, undefined
        set(&mut c, "d", 7.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
        // still refused: the array keeps its six points
        set(&mut c, "n", 3.0);
        assert!(!defined(&c, "s"));
        assert_eq!(fault(&c, "s"), None);
        // degree 5 passes the six, and three points have no room for it
        set(&mut c, "d", 5.0);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        assert!(!defined(&c, "s"));
        assert_eq!(sample(&c, "s", 0.35), None);
    }

    /// After a throw, a degree the remembered count admits and the system
    /// has room for computes a new solution and clears the failure.
    #[test]
    fn a_fitting_degree_recovers_with_a_new_solution() {
        let mut c = run(&["n = 6", "d = 5", &format!("s = Spline({MEASURED}, d)")]);
        let before = sample(&c, "s", 0.35);
        set(&mut c, "n", 3.0);
        assert_eq!(sample(&c, "s", 0.35), before);
        set(&mut c, "d", 3.0);
        assert_eq!(fault(&c, "s"), None);
        assert_eq!(c.update_fault(c.id("d").unwrap()), None);
        assert!(defined(&c, "s"));
        let recovered = sample(&c, "s", 0.35);
        assert!(recovered.is_some_and(|(x, y)| x.is_finite() && y.is_finite()));
        assert_ne!(recovered, before);
        // the retained solution was replaced: a later throw keeps the new one
        set(&mut c, "n", 1.0);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        assert!(defined(&c, "s"));
        assert_eq!(sample(&c, "s", 0.35), recovered);
    }

    /// `n`, whether `s` is defined, its sample at 0.35, the exception of
    /// the update below `n` and the exception `s` holds.
    type Repeat = (
        Value,
        bool,
        Option<(f64, f64)>,
        Option<SplineFault>,
        Option<SplineFault>,
    );

    fn repeat_state(c: &Construction) -> Repeat {
        let n = c.id("n").unwrap();
        (
            c.value(n),
            defined(c, "s"),
            sample(c, "s", 0.35),
            c.update_fault(n),
            fault(c, "s"),
        )
    }

    /// One update of `n` to `value`: the typed literal (`n = 1`) or the
    /// set of `SetValue` (`set_number`).
    fn assign(c: &mut Construction, typed: bool, value: u32) {
        if typed {
            script::exec(c, &format!("n = {value}")).unwrap();
        } else {
            set(c, "n", f64::from(value));
        }
    }

    /// Measured at the pin (`n = 4`, `l0 = Sequence(...)`, `s = Spline(l0)`):
    /// the first `n = 1` or `SetValue(n, 1)` throws and `s` keeps its curve;
    /// the second one succeeds in all four combinations of the two forms
    /// and leaves `s` undefined; `SetValue(n, 4)` then succeeds as well.
    /// `compute` resized `doublePoints` to one point before the throw, so
    /// every later one stops at `degreeValue > doublePoints.length + 1`.
    ///
    /// The set after a typed literal is the case that kept the exception:
    /// it only drops the literal, the list keeps its value, and the spline
    /// was not computed again.
    #[test]
    fn the_same_value_again_undefines_a_faulted_spline_in_either_form() {
        use SplineFault::IndexOutOfBounds;
        for (first, second) in [(true, false), (false, true), (true, true), (false, false)] {
            let case = format!("typed first: {first}, typed second: {second}");
            let mut c = run(&["n = 4", &format!("l0 = {POINTS}"), "s = Spline(l0)"]);
            let before = sample(&c, "s", 0.35);
            assert!(before.is_some(), "{case}");
            let n = c.id("n").unwrap();
            let s = c.id("s").unwrap();

            assign(&mut c, first, 1);
            let thrown = (
                Value::Number(1.0),
                true,
                before,
                Some(IndexOutOfBounds),
                Some(IndexOutOfBounds),
            );
            assert_eq!(repeat_state(&c), thrown, "{case}");

            let undefined = (Value::Number(1.0), false, None, None, None);
            assign(&mut c, second, 1);
            assert_eq!(repeat_state(&c), undefined, "{case}");
            // the value is used again and again: nothing is left to throw,
            // whichever form follows which
            for typed in [second, !second, !second, second] {
                assign(&mut c, typed, 1);
                assert_eq!(repeat_state(&c), undefined, "{case}");
            }
            // the objects are the ones the document made
            assert_eq!((c.id("n"), c.id("s")), (Some(n), Some(s)), "{case}");

            // one remembered point refuses degree 3 on four points as well
            assign(&mut c, false, 4);
            assert_eq!(
                repeat_state(&c),
                (Value::Number(4.0), false, None, None, None),
                "{case}"
            );
        }
    }

    /// The same with the degree overload, where three points remain: the
    /// typed `n = 3` throws for degree 5 and the set of 3 after it finds
    /// the three remembered points.
    #[test]
    fn the_same_value_again_undefines_a_faulted_spline_with_a_degree() {
        use SplineFault::IndexOutOfBounds;
        for (first, second) in [(true, false), (false, true)] {
            let case = format!("typed first: {first}, typed second: {second}");
            let mut c = run(&["n = 6", &format!("s = Spline({MEASURED}, 5)")]);
            let before = sample(&c, "s", 0.35);
            assert!(near(before, MEASURED_AT), "{case}: {before:?}");
            assign(&mut c, first, 3);
            assert_eq!(
                repeat_state(&c),
                (
                    Value::Number(3.0),
                    true,
                    before,
                    Some(IndexOutOfBounds),
                    Some(IndexOutOfBounds)
                ),
                "{case}"
            );
            assign(&mut c, second, 3);
            let undefined = (Value::Number(3.0), false, None, None, None);
            assert_eq!(repeat_state(&c), undefined, "{case}");
            assign(&mut c, first, 3);
            assert_eq!(repeat_state(&c), undefined, "{case}");
            assign(&mut c, false, 6);
            assert_eq!(
                repeat_state(&c),
                (Value::Number(6.0), false, None, None, None),
                "{case}"
            );
        }
    }

    /// A typed literal of the value the number has, on a spline that did
    /// not throw, is a plain update: the solution stays bit for bit, and
    /// so does the set that drops the literal afterwards.
    #[test]
    fn the_same_value_again_keeps_a_spline_that_did_not_throw() {
        let mut c = run(&["n = 4", &format!("l0 = {POINTS}"), "s = Spline(l0)"]);
        let expected = (Value::Number(4.0), true, sample(&c, "s", 0.35), None, None);
        assert!(expected.2.is_some());
        for typed in [true, false, false, true] {
            assign(&mut c, typed, 4);
            assert_eq!(repeat_state(&c), expected, "typed: {typed}");
        }
    }

    /// `updateCascade` computes the spline again for a new value of `n`
    /// that leaves the list as it is (derived from `AlgoElement.update`,
    /// not measured): the sequence up to 1.5 still has its one point, the
    /// degree is refused and the exception is gone.
    #[test]
    fn a_new_value_that_keeps_the_list_computes_the_faulted_spline_again() {
        let mut c = run(&["n = 4", &format!("l0 = {POINTS}"), "s = Spline(l0)"]);
        set(&mut c, "n", 1.0);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        set(&mut c, "n", 1.5);
        assert_eq!(
            repeat_state(&c),
            (Value::Number(1.5), false, None, None, None)
        );
    }

    /// A rollback over the repeat restores the number; the spline is not
    /// handed its exception back by the recomputation.
    #[test]
    fn a_rollback_after_the_repeat_does_not_bring_the_exception_back() {
        let mut c = run(&["n = 4", &format!("l0 = {POINTS}"), "s = Spline(l0)"]);
        script::exec(&mut c, "n = 1").unwrap();
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
        set(&mut c, "n", 1.0);
        assert_eq!(fault(&c, "s"), None);
        let checkpoint = c.checkpoint();
        script::exec(&mut c, "t = Spline(l0)").unwrap();
        assert!(c.rollback(checkpoint).is_ok());
        assert!(c.id("t").is_none());
        assert_eq!(
            repeat_state(&c),
            (Value::Number(1.0), false, None, None, None)
        );
        set(&mut c, "n", 1.0);
        assert_eq!(
            repeat_state(&c),
            (Value::Number(1.0), false, None, None, None)
        );
    }

    /// The kept solution belongs to its object: a spline made later from
    /// the same list and degree starts from the list as it is.
    #[test]
    fn the_kept_solution_is_not_shared_with_another_spline() {
        let mut c = run(&["n = 4", &format!("l0 = {MEASURED}"), "s = Spline(l0)"]);
        let before = sample(&c, "s", 0.35);
        set(&mut c, "n", 1.0);
        script::exec(&mut c, "t = Spline(l0)").unwrap();
        assert!(!defined(&c, "t"));
        assert_eq!(fault(&c, "t"), None);
        assert_eq!(sample(&c, "t", 0.35), None);
        assert!(defined(&c, "s"));
        assert_eq!(sample(&c, "s", 0.35), before);
        assert_eq!(fault(&c, "s"), Some(SplineFault::IndexOutOfBounds));
    }
}

#[cfg(test)]
mod stack_tests {
    use crate::{script, Construction, Value};

    /// The derivatives of a long spline do not recurse per piece: they
    /// fit a 1 MiB thread in a debug build.
    #[test]
    fn long_spline_derivatives_fit_a_small_stack() {
        let worker = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(|| {
                let mut c = Construction::new();
                for line in [
                    "n = 5",
                    "s = Spline(Sequence((k, sin(k)), k, 1, n))",
                    "d = Derivative(s)",
                    "e = NDerivative(s)",
                ] {
                    script::exec(&mut c, line).unwrap();
                }
                let n = c.id("n").unwrap();
                c.set_number(n, 3000.0).unwrap();
                // the last piece is the end of the chain of conditions
                ["s", "d", "e"].map(|label| {
                    let id = c.id(label).unwrap();
                    !matches!(c.value(id), Value::Undefined)
                        && c.curve_sample(id, 1.0)
                            .is_some_and(|(x, y)| x.is_finite() && y.is_finite())
                })
            })
            .unwrap();
        assert_eq!(worker.join().unwrap(), [true; 3]);
    }
}

#[cfg(test)]
mod locus_tests {
    use crate::{script, Construction, Value};

    /// Locus sampling works on a copy: the live spline keeps its
    /// remembered point count (case `funcrest-splinelong-009`).
    #[test]
    fn locus_sampling_leaves_the_live_state() {
        let mut c = Construction::new();
        for line in ["a = 4", "l0 = Sequence((k, k), k, 1, a)", "s = Spline(l0)"] {
            script::exec(&mut c, line).unwrap();
        }
        let a = c.id("a").unwrap();
        c.restore_slider_bounds(a, [Some("2"), Some("4")]).unwrap();
        for line in [
            "P = Point(s, 0.5)",
            "O = (0, 0)",
            "Q = Midpoint(P, O)",
            "l = Locus(Q, a)",
        ] {
            script::exec(&mut c, line).unwrap();
        }
        // the samples at two points do not shrink the live count of four
        c.set_number(a, 3.0).unwrap();
        assert!(!matches!(c.value(c.id("s").unwrap()), Value::Undefined));
    }
}
