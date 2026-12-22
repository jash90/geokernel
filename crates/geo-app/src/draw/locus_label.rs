// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawLocus.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/plot/CurvePlotterUtils.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Where a locus draws its label (`DrawLocus.update`). A pen stroke draws
//! none: `GeoLocusStroke.isLabelVisible` is false.

use geo_kernel::LocusPoint;

/// The label of a locus: at its point with the least sum of coordinates,
/// starting from the last finite one (`DrawLocus.setLabelPosition`), 5
/// pixels to the right and 4 pixels plus the font size lower, on whole
/// pixels; `None` for a locus without a finite point.
pub(super) fn anchor(
    points: &[LocusPoint],
    screen: impl Fn(f64, f64) -> (f64, f64),
    font_size: f64,
) -> Option<(f64, f64)> {
    let last = points
        .iter()
        .rev()
        .find(|p| p.x.is_finite() && p.y.is_finite())?;
    let (mut x, mut y) = (last.x, last.y);
    for p in points {
        if p.x.is_finite() && p.y.is_finite() && p.x + p.y < x + y {
            (x, y) = (p.x, p.y);
        }
    }
    let (sx, sy) = screen(x, y);
    Some((
        f64::from(sx as i32) + 5.0,
        f64::from(sy as i32) + 4.0 + font_size,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64) -> LocusPoint {
        LocusPoint {
            x,
            y,
            line_to: true,
        }
    }

    #[test]
    fn the_label_goes_to_the_lowest_left_point_from_the_last_finite_one() {
        let screen = |x: f64, y: f64| (10.0 * x, 100.0 - 10.0 * y);
        let points = [
            point(2.0, 3.0),
            point(-1.0, 4.5),
            point(1.0, 1.0),
            point(f64::NAN, -9.0),
        ];
        // (1, 1) has the least sum: 10.0 + 5, 90.0 + 4 + 16
        assert_eq!(anchor(&points, screen, 16.0), Some((15.0, 110.0)));
        // an equal sum keeps the last finite point
        let tie = [point(0.0, 2.0), point(1.0, 1.0)];
        assert_eq!(anchor(&tie, screen, 16.0), Some((15.0, 110.0)));
        assert_eq!(anchor(&[point(f64::NAN, 0.0)], screen, 16.0), None);
    }
}
