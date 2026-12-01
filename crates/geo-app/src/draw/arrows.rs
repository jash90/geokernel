//! The arrow heads of a slope field drawn as arrows.

// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoSlopeField.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use geo_kernel::{Construction, Def, Id, LocusDef, LocusPoint};

/// Whether `id` is a slope field.
pub(super) fn is_slope_field(c: &Construction, id: Id) -> bool {
    matches!(c.def(id), Def::Locus(LocusDef::SlopeField(_)))
}

/// `AlgoSlopeField.drawArrowHead` for every stroke of the field, in world
/// coordinates: the two ends of the head and its tip, the end of the
/// stroke. A head is a quarter of the stroke long and half as wide.
pub(super) fn heads(points: &[LocusPoint]) -> impl Iterator<Item = [(f64, f64); 3]> + '_ {
    points.windows(2).filter_map(|pair| {
        let [from, to] = [pair[0], pair[1]];
        if from.line_to || !to.line_to || (from.x, from.y) == (to.x, to.y) {
            return None;
        }
        let (mut vx, mut vy) = ((to.x - from.x) / 4.0, (to.y - from.y) / 4.0);
        let (fx, fy) = (to.x - vx, to.y - vy);
        vx /= 2.0;
        vy /= 2.0;
        let head = [(fx - vy, fy + vx), (to.x, to.y), (fx + vy, fy - vx)];
        head.iter()
            .all(|&(x, y)| x.is_finite() && y.is_finite())
            .then_some(head)
    })
}
