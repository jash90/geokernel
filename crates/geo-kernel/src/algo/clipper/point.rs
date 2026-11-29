// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
//   source/shared/common/src/main/java/org/geogebra/common/util/clipper/Point.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyDouble.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The comparisons of `Point.DoublePoint`.

use super::Pt;
use crate::tol::STANDARD_PRECISION;

/// `DoubleUtil.isEqual(a, b)`: equal, or within the standard precision of
/// each other on either side.
pub(super) fn equal(a: f64, b: f64) -> bool {
    a == b || (a - STANDARD_PRECISION) <= b && b <= (a + STANDARD_PRECISION)
}

/// `Point.equals` of two `DoublePoint`s: `DoubleUtil.isEqual` on both
/// coordinates. So the clipper treats points up to `1e-8` apart as one point.
pub(super) fn points_equal(a: Pt, b: Pt) -> bool {
    equal(a.0, b.0) && equal(a.1, b.1)
}

/// `Point.slopesEqual(pt1, pt2, pt3)`: the three points lie on one line,
/// compared exactly.
pub(super) fn slopes_equal3(pt1: Pt, pt2: Pt, pt3: Pt) -> bool {
    (pt1.1 - pt2.1) * (pt2.0 - pt3.0) - (pt1.0 - pt2.0) * (pt2.1 - pt3.1) == 0.0
}

/// `Point.DoublePoint.getDeltaX`: the inverted slope of the segment from
/// `pt1` to `pt2`, or the horizontal flag for a level segment.
pub(super) fn delta_x(pt1: Pt, pt2: Pt) -> f64 {
    if pt1.1 == pt2.1 {
        return super::HORIZONTAL;
    }
    (pt2.0 - pt1.0) / (pt2.1 - pt1.1)
}

/// Java's `Math.max`, which is NaN when either argument is.
pub(super) fn math_max(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        b
    } else if a >= b {
        a
    } else {
        b
    }
}

/// Java's `Math.min`, which is NaN when either argument is.
pub(super) fn math_min(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && b.is_sign_negative() {
        b
    } else if a <= b {
        a
    } else {
        b
    }
}
