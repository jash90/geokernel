// Translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java (binomBig)
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoNpR.java (nPrBig)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The exact products of `binomBig` and `nPrBig`, which multiply
//! `BigInteger`s and round the result once (`BigInteger.doubleValue`).
//! Both run only when the log-gamma estimate is finite, so the product
//! has about 1024 bits at most and `nCr` takes at most about 1030 steps,
//! `nPr` about 170 factors.

use std::cmp::Ordering;

/// The most steps one product takes; far above what a finite result
/// allows, it only guards against an estimate that is finite by mistake.
const MAX_STEPS: u64 = 1 << 16;
const LONG_LIMIT: f64 = (1_u64 << 63) as f64;

/// An unsigned integer in base 2^32, least significant limb first, with
/// no trailing zero limbs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Big(Vec<u32>);

impl Big {
    fn small(v: u64) -> Self {
        let mut big = Big(vec![v as u32, (v >> 32) as u32]);
        big.trim();
        big
    }

    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    /// JDK 17's decimal conversion of whole doubles up to 2^63, the
    /// largest possible result of converting a Java long to double.
    fn from_decimal(x: f64) -> Self {
        debug_assert!((0.0..=LONG_LIMIT).contains(&x) && x == x.trunc());
        if x == LONG_LIMIT {
            return Big::small(9_223_372_036_854_776_000);
        }
        // FloatingDecimal rounds the integer to a decimal place selected
        // from its binary exponent. This can keep more than 17 digits.
        let integer = x as u64;
        let exponent = integer.checked_ilog2().unwrap_or(0);
        let insignificant = (1_u64 << exponent.saturating_sub(54)).ilog10();
        let place = 10_u64.pow(insignificant);
        Big::small(((integer + place / 2) / place) * place)
    }

    fn mul(&self, other: &Big) -> Big {
        let mut out = vec![0u32; self.0.len() + other.0.len()];
        for (i, &a) in self.0.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.0.iter().enumerate() {
                let v = u64::from(a) * u64::from(b) + u64::from(out[i + j]) + carry;
                out[i + j] = v as u32;
                carry = v >> 32;
            }
            let mut k = i + other.0.len();
            while carry > 0 {
                let v = u64::from(out[k]) + carry;
                out[k] = v as u32;
                carry = v >> 32;
                k += 1;
            }
        }
        let mut big = Big(out);
        big.trim();
        big
    }

    /// Exact division by a small divisor (`binomBig` divides exactly).
    fn div_small(&mut self, d: u32) {
        let mut rem = 0u64;
        for limb in self.0.iter_mut().rev() {
            let v = (rem << 32) | u64::from(*limb);
            *limb = (v / u64::from(d)) as u32;
            rem = v % u64::from(d);
        }
        self.trim();
    }

    fn add_one(&mut self) {
        for limb in &mut self.0 {
            let (v, overflow) = limb.overflowing_add(1);
            *limb = v;
            if !overflow {
                return;
            }
        }
        self.0.push(1);
    }

    fn sub_one(&mut self) {
        for limb in &mut self.0 {
            let (v, borrow) = limb.overflowing_sub(1);
            *limb = v;
            if !borrow {
                break;
            }
        }
        self.trim();
    }

    fn cmp(&self, other: &Big) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }

    /// `BigInteger.doubleValue`: rounded to nearest, ties to even.
    fn to_f64(&self) -> f64 {
        let bits =
            self.0.len() as u64 * 32 - self.0.last().map_or(32, |l| l.leading_zeros()) as u64;
        if bits <= 64 {
            let low = self.0.first().copied().unwrap_or(0);
            let high = self.0.get(1).copied().unwrap_or(0);
            return ((u64::from(high) << 32) | u64::from(low)) as f64;
        }
        let shift = bits - 64;
        let bit = |i: u64| (self.0[(i / 32) as usize] >> (i % 32)) & 1;
        let mut top = 0u64;
        for i in (shift..bits).rev() {
            top = (top << 1) | u64::from(bit(i));
        }
        // The bits below the top 64 only break ties: one sticky bit at the
        // bottom rounds as the full value would.
        let sticky = (0..shift).any(|i| bit(i) == 1);
        let rounded = (top | u64::from(sticky)) as f64;
        if shift > 1023 {
            return f64::INFINITY;
        }
        // Split the power so neither factor overflows on its own.
        let half = (shift / 2) as i32;
        rounded * 2f64.powi(half) * 2f64.powi(shift as i32 - half)
    }
}

/// `MyMath.binomBig(n, r)` for whole `n >= r >= 0`; `None` past the step guard.
pub(crate) fn binom_big(n: f64, r: f64) -> Option<f64> {
    let mut nn = Big::from_decimal(n);
    let rr = Big::from_decimal(r);
    let mut ncr = Big::small(1);
    let mut dd = 1u64;
    while Big::small(dd).cmp(&rr) != Ordering::Greater {
        if dd > MAX_STEPS {
            return None;
        }
        super::eval::work(1);
        ncr = ncr.mul(&nn);
        ncr.div_small(dd as u32);
        nn.sub_one();
        dd += 1;
    }
    Some(ncr.to_f64())
}

/// `AlgoNpR.nPrBig(n, r)`: the product of the integers after the decimal
/// of `n - r` up to the decimal of `n`; `None` past the step guard.
pub(crate) fn n_pr_big(n: f64, r: f64) -> Option<f64> {
    let lower = n - r;
    if lower == n {
        return Some(1.0);
    }
    if n > LONG_LIMIT {
        // Different doubles at this scale have decimal integers separated
        // by at least 100. The top 17 factors alone overflow binary64.
        return Some(f64::INFINITY);
    }
    let nn = Big::from_decimal(n);
    let mut nr = Big::from_decimal(lower);
    nr.add_one();
    let mut product = Big::small(1);
    let mut steps = 0u64;
    while nr.cmp(&nn) != Ordering::Greater {
        steps += 1;
        if steps > MAX_STEPS {
            return None;
        }
        super::eval::work(1);
        product = product.mul(&nr);
        if product.0.len() > 32 {
            return Some(f64::INFINITY);
        }
        nr.add_one();
    }
    Some(product.to_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_decimals_match_jdk_17() {
        assert_eq!(Big::from_decimal(0.0), Big(Vec::new()));
        assert_eq!(Big::from_decimal(1e17).to_f64(), 1e17);
        assert_eq!(Big::from_decimal(12345.0), Big::small(12345));
        // 2^53 + 2 prints as 9.007199254740994e15
        assert_eq!(
            Big::from_decimal(9007199254740994.0),
            Big::small(9007199254740994)
        );
        assert_eq!(
            Big::from_decimal(2f64.powi(60)),
            Big::small(1152921504606846980)
        );
        assert_eq!(
            Big::from_decimal(2f64.powi(62)),
            Big::small(4611686018427387900)
        );
        assert_eq!(
            Big::from_decimal(2f64.powi(63)),
            Big::small(9223372036854776000)
        );
    }

    #[test]
    fn double_value_rounds_to_nearest_even() {
        // 2^64 + 2^11 is a tie between 2^64 and 2^64 + 2^12: even wins.
        let mut tie = Big(vec![1 << 11, 0, 1]);
        assert_eq!(tie.to_f64(), 18446744073709551616.0);
        // one more unit above the tie rounds up
        tie.0[0] += 1;
        assert_eq!(tie.to_f64(), 18446744073709555712.0);
    }

    #[test]
    fn products_match_big_integer() {
        // Values of the reference's BigInteger products, as bits.
        let cases: [(f64, f64, u64); 6] = [
            (200.0, 100.0, 0x4c2c_d9b5_350c_56ae),
            (1030.0, 500.0, 0x7ff0_0000_0000_0000),
            (130.0, 65.0, 0x47d1_e156_f578_afa4),
            (1000.0, 3.0, 0x41a3_cf03_b000_0000),
            (1e17, 3.0, 0x4a5c_826d_f3d2_a7aa),
            (36028797018963968.0, 2.0, 0x46c0_0000_0000_0000),
        ];
        for (n, r, bits) in cases {
            assert_eq!(
                binom_big(n, r).map(f64::to_bits),
                Some(bits),
                "nCr({n}, {r})"
            );
        }
        let cases: [(f64, f64, u64); 3] = [
            (60.0, 30.0, 0x4a35_76d8_4763_1fd5),
            (170.0, 170.0, 0x7fa4_ab78_6441_8639),
            (1e15, 7.0, 0x55bb_e7ab_d378_1e26),
        ];
        for (n, r, bits) in cases {
            assert_eq!(
                n_pr_big(n, r).map(f64::to_bits),
                Some(bits),
                "nPr({n}, {r})"
            );
        }
    }

    #[test]
    fn count_commands_use_the_jdk_17_operand_decimals() {
        // kernelmathprecision/binomial and kernelmathprecision/permutations.
        // Relative tolerance alone would mask the nCr discrepancy.
        let n = 18_014_398_509_481_992.0;
        assert_eq!(
            super::super::math::binomial(n, 2.0).to_bits(),
            0x46a0_0000_0000_0004
        );
        assert_eq!(
            super::super::math::n_pr(n, 3.0).to_bits(),
            0x4d70_0000_0000_0007
        );
        assert_eq!(super::super::math::n_pr(2f64.powi(64), 3.0), 1.0);
        assert_eq!(
            super::super::math::n_pr(2f64.powi(64), 2048.0),
            f64::INFINITY
        );
    }
}
