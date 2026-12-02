//! The slope triangle of a `Slope` number.

// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawSlope.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSlope.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use geo_kernel::algo::measure::MeasureDef;
use geo_kernel::kernel::{Construction, Def, Id, Kind, Value};

/// The attribute `key` of the last tag `name` the file saved for `id`.
pub(super) fn saved_attr<'c>(
    c: &'c Construction,
    id: Id,
    name: &str,
    key: &str,
) -> Option<&'c str> {
    let tags = c.appearance(id).saved_tags.as_ref()?;
    let tag = tags.tags.iter().rev().find(|tag| tag.name == name)?;
    tag.attributes
        .iter()
        .find(|[k, _]| k == key)
        .map(|[_, value]| value.as_str())
}

/// `GeoNumeric.slopeTriangleSize`: 1 unless the file saved another.
pub(super) fn triangle_size(c: &Construction, id: Id) -> i32 {
    saved_attr(c, id, "slopeTriangleSize", "val")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(1)
}

/// The line or function a `Slope` number measures.
pub(super) fn measured(c: &Construction, id: Id) -> Option<Id> {
    match c.def(id) {
        Def::Measure(MeasureDef::Slope(l)) => Some(l),
        _ => None,
    }
}

/// The slope triangle on the screen (`DrawSlope.update`): the corner on
/// the line, the corner `size` units to the right and the one above or
/// below it; `screen` maps world to screen points.
pub(super) struct Triangle {
    pub corners: [(f64, f64); 3],
    pub size: i32,
    /// The world height, `slope * size`.
    pub height: f64,
}

pub(super) fn triangle(
    c: &Construction,
    id: Id,
    (xscale, yscale): (f64, f64),
    screen: impl Fn(f64, f64) -> (f64, f64),
) -> Option<Triangle> {
    let line = measured(c, id)?;
    let Value::Number(slope) = c.value(id) else {
        return None;
    };
    let size = triangle_size(c, id);
    let height = slope * f64::from(size);
    let pixels = yscale * height;
    if pixels.is_nan() || pixels.abs() > f64::from(f32::MAX) {
        return None;
    }
    let (x, y) = screen_point_on_line(c, line).map(|(x, y)| screen(x, y))?;
    let right = x + xscale * f64::from(size);
    let corners = [(x, y), (right, y), (right, y - pixels)];
    corners
        .iter()
        .all(|&(x, y)| x.is_finite() && y.is_finite())
        .then_some(Triangle {
            corners,
            size,
            height,
        })
}

/// `AlgoSlope.getInhomPointOnLine`: the start point of the line, else
/// where it meets the y-axis; for a function the point at x = 0.
fn screen_point_on_line(c: &Construction, line: Id) -> Option<(f64, f64)> {
    match c.value(line) {
        Value::Segment { x1, y1, .. } => Some((x1, y1)),
        Value::Ray { x, y, .. } => Some((x, y)),
        Value::Line { b, c: z, .. } if c.kind(line) == Kind::Line => {
            c.line_start_point(line).or_else(|| Some((0.0, -z / b)))
        }
        _ if c.kind(line) == Kind::Function => Some((0.0, c.function_value(line, 0.0)?)),
        _ => None,
    }
}

/// The label of a slope triangle (`DrawSlope.update`): with a size above
/// one the size before the name, else `None` for the usual label.
pub(super) fn label(c: &Construction, id: Id, triangle: &Triangle, mode: i32) -> Option<String> {
    use geo_kernel::kernel::control::resolve_label_mode;
    if triangle.size <= 1 {
        return None;
    }
    let value = || c.format_display_number(triangle.height);
    Some(match resolve_label_mode(mode, 0) {
        1 => format!("{} {} = {}", triangle.size, c.label(id), value()),
        2 => value(),
        _ => format!("{} {}", triangle.size, c.label(id)),
    })
}
