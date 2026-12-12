// Translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMedian.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.
// and from Apache Commons Math 3.6 as bundled by GeoGebra (math-cross-platform 3.6.3):
//   org/apache/commons/math3/stat/descriptive/rank/Percentile.java
//   org/apache/commons/math3/util/KthSelector.java
//   org/apache/commons/math3/util/MedianOf3PivotingStrategy.java
// Licensed to the Apache Software Foundation under the Apache License 2.0.

//! Rank statistics as the reference computes them: the legacy percentile
//! estimate over a partially sorted work array, and the value and
//! frequency tables of `AlgoMedian.convertValueFreqListToArrays` with their
//! 32-bit integer counts.

/// `KthSelector.MIN_SELECT_SIZE`.
const MIN_SELECT_SIZE: usize = 15;
/// `Percentile.PIVOTS_HEAP_LENGTH` (`0x1 << MAX_CACHED_LEVELS - 1`).
const PIVOTS_HEAP_LENGTH: usize = 512;

/// `Percentile.evaluate(p)` with the default `Percentile()`: legacy
/// estimation on the data reference itself, so undefined samples stay in
/// the work array, and the quickselect with median-of-3 pivots places them
/// where their position takes them. `p` is in `(0, 100]` and `work` has
/// two or more samples. `charge` meters the elements each partition and
/// each final sort visit; `None` when it refuses.
pub(super) fn legacy_percentile(
    work: &mut [f64],
    p: f64,
    charge: &mut dyn FnMut(u64) -> bool,
) -> Option<f64> {
    let length = work.len();
    let quantile = p / 100.0;
    // `EstimationType.LEGACY.index`
    let pos = if quantile == 0.0 {
        0.0
    } else if quantile == 1.0 {
        length as f64
    } else {
        quantile * (length as f64 + 1.0)
    };
    let mut heap = [-1i32; PIVOTS_HEAP_LENGTH];
    let mut select = |work: &mut [f64], k: usize| select(work, &mut heap, k, charge);
    // `EstimationType.estimate`
    if pos < 1.0 {
        return select(work, 0);
    }
    if pos >= length as f64 {
        return select(work, length - 1);
    }
    let floor = pos.floor();
    let int_pos = floor as usize;
    let dif = pos - floor;
    let lower = select(work, int_pos - 1)?;
    let upper = select(work, int_pos)?;
    Some(lower + dif * (upper - lower))
}

/// `KthSelector.select` with a pivots heap.
fn select(
    work: &mut [f64],
    heap: &mut [i32; PIVOTS_HEAP_LENGTH],
    k: usize,
    charge: &mut dyn FnMut(u64) -> bool,
) -> Option<f64> {
    let (mut begin, mut end, mut node) = (0, work.len(), 0);
    while end - begin > MIN_SELECT_SIZE {
        let pivot = if node < PIVOTS_HEAP_LENGTH && heap[node] >= 0 {
            heap[node] as usize
        } else {
            if !charge((end - begin) as u64) {
                return None;
            }
            let pivot = partition(work, begin, end, median_of_3(work, begin, end));
            if node < PIVOTS_HEAP_LENGTH {
                heap[node] = pivot as i32;
            }
            pivot
        };
        if k == pivot {
            return Some(work[k]);
        } else if k < pivot {
            end = pivot;
            node = (2 * node + 1).min(PIVOTS_HEAP_LENGTH);
        } else {
            begin = pivot + 1;
            node = (2 * node + 2).min(PIVOTS_HEAP_LENGTH);
        }
    }
    if !charge((end - begin) as u64) {
        return None;
    }
    // `Arrays.sort(double[], int, int)`: -0 before +0, NaN last.
    work[begin..end].sort_unstable_by(f64::total_cmp);
    Some(work[k])
}

/// `MedianOf3PivotingStrategy.pivotIndex`.
fn median_of_3(work: &[f64], begin: usize, end: usize) -> usize {
    let inclusive_end = end - 1;
    let middle = begin + (inclusive_end - begin) / 2;
    let (w_begin, w_middle, w_end) = (work[begin], work[middle], work[inclusive_end]);
    if w_begin < w_middle {
        if w_middle < w_end {
            middle
        } else if w_begin < w_end {
            inclusive_end
        } else {
            begin
        }
    } else if w_begin < w_end {
        begin
    } else if w_middle < w_end {
        inclusive_end
    } else {
        middle
    }
}

/// `KthSelector.partition`.
fn partition(work: &mut [f64], begin: usize, end: usize, pivot: usize) -> usize {
    let value = work[pivot];
    work[pivot] = work[begin];
    let mut i = begin + 1;
    let mut j = end - 1;
    while i < j {
        while i < j && work[j] > value {
            j -= 1;
        }
        while i < j && work[i] < value {
            i += 1;
        }
        if i < j {
            work.swap(i, j);
            i += 1;
            j -= 1;
        }
    }
    if i >= end || work[i] > value {
        i -= 1;
    }
    work[begin] = work[i];
    work[i] = value;
    i
}

/// The sorted distinct values and their frequencies, and the sum `n` of
/// the frequencies (`AlgoMedian.convertValueFreqListToArrays`): the
/// counts are `(int)` casts of the frequencies, and repeated values and
/// the total add them in 32-bit arithmetic that wraps.
pub(super) struct Table {
    rows: Vec<(f64, i32)>,
    pub(super) n: i32,
}

impl Table {
    /// The table of value and frequency pairs, keyed as a
    /// `TreeMap<Double, Integer>`: NaN is one key above all others and -0
    /// a key below +0.
    pub(super) fn new(pairs: impl Iterator<Item = (f64, f64)>) -> Self {
        let mut rows: Vec<(f64, i32)> = pairs
            .map(|(value, frequency)| {
                let value = if value.is_nan() { f64::NAN } else { value };
                (value, frequency as i32)
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.dedup_by(|later, kept| {
            let same = later.0.total_cmp(&kept.0).is_eq();
            if same {
                kept.1 = kept.1.wrapping_add(later.1);
            }
            same
        });
        let n = rows.iter().fold(0i32, |n, row| n.wrapping_add(row.1));
        Self { rows, n }
    }

    /// `AlgoMedian.getValueAt`: the value at `index` of the expanded data,
    /// with the running count in 32-bit arithmetic.
    pub(super) fn value_at(&self, index: i32) -> f64 {
        let mut cumulative = 0i32;
        for &(value, count) in &self.rows {
            cumulative = cumulative.wrapping_add(count);
            if index < cumulative {
                return value;
            }
        }
        f64::NAN
    }

    /// The number of rows, which bounds the work of [`Self::value_at`].
    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn percentile(data: &[f64], p: f64) -> f64 {
        legacy_percentile(&mut data.to_vec(), p, &mut |_| true).unwrap()
    }

    #[test]
    fn undefined_samples_take_the_place_the_selection_gives_them() {
        // Recorded with the pinned reference (`kernelparity-percentile`).
        let mut down = vec![f64::NAN];
        down.extend((1..=15).rev().map(f64::from));
        assert!((percentile(&down, 80.0) - 13.6).abs() < 1e-12);
        let mut up: Vec<f64> = (1..=15).map(f64::from).collect();
        up.push(f64::NAN);
        assert!((percentile(&up, 80.0) - 12.6).abs() < 1e-12);
    }

    #[test]
    fn signed_zeros_keep_the_order_of_the_selection() {
        let mut zeros = vec![-0.0];
        zeros.extend([0.0; 15]);
        assert!(percentile(&zeros, 1.0).is_sign_positive());
    }

    #[test]
    fn tables_wrap_their_counts() {
        let table = Table::new([(1.0, 2e9), (1.0, 2e9), (2.0, 1.0)].into_iter());
        assert_eq!(table.len(), 2);
        assert_eq!(table.n, 2_000_000_000i32.wrapping_mul(2).wrapping_add(1));
        // The running count wraps below the index and finds no value.
        assert!(table.value_at(-5).is_nan());
        assert_eq!(Table::new([(1.0, 1.0)].into_iter()).value_at(-5), 1.0);
        let saturated = Table::new([(3.0, 1e12), (-0.0, 1.0), (0.0, 1.0)].into_iter());
        assert_eq!(saturated.n, i32::MAX.wrapping_add(2));
        assert!(saturated.value_at(0).is_sign_negative());
    }
}
