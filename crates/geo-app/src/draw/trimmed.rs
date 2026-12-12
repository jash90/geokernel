// Based on GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianDraw.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoAxis.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Path fragments inside the 30-pixel disc of an intersection point.

use super::region::{Bounds, Point, Region, Triangle};
use eframe::egui::{Pos2, Vec2};

pub(super) const RADIUS: f64 = 30.0;

pub(super) fn segment(center: Pos2, [a, b]: [Pos2; 2]) -> Option<[Pos2; 2]> {
    let relative = |p: Pos2| {
        (
            f64::from(p.x) - f64::from(center.x),
            f64::from(p.y) - f64::from(center.y),
        )
    };
    let (ax, ay) = relative(a);
    let (bx, by) = relative(b);
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx.hypot(dy);
    if !length.is_finite() || length == 0.0 {
        return None;
    }

    let (ux, uy) = (dx / length, dy / length);
    let perpendicular = ax * uy - ay * ux;
    let half_chord = (RADIUS * RADIUS - perpendicular * perpendicular).sqrt();
    let lo = (ax * ux + ay * uy).max(-half_chord);
    let hi = (bx * ux + by * uy).min(half_chord);
    if !half_chord.is_finite() || lo >= hi {
        return None;
    }
    let point = |distance| {
        Pos2::new(
            (f64::from(center.x) + perpendicular * uy + distance * ux) as f32,
            (f64::from(center.y) - perpendicular * ux + distance * uy) as f32,
        )
    };
    let radius_squared = (RADIUS * RADIUS) as f32;
    Some([
        if center.distance_sq(a) <= radius_squared {
            a
        } else {
            point(lo)
        },
        if center.distance_sq(b) <= radius_squared {
            b
        } else {
            point(hi)
        },
    ])
}

pub(super) fn path(
    center: Pos2,
    points: impl IntoIterator<Item = Pos2>,
    mut draw: impl FnMut(Vec<Pos2>),
) {
    let mut previous = None;
    let mut run = Vec::new();
    for point in points {
        if let Some([a, b]) = previous.and_then(|last| segment(center, [last, point])) {
            if run.last() != Some(&a) {
                if run.len() >= 2 {
                    draw(std::mem::take(&mut run));
                }
                run.push(a);
            }
            run.push(b);
        }
        previous = Some(point);
    }
    if run.len() >= 2 {
        draw(run);
    }
}

/// DrawPoint.drawClippedSection clips the entire drawable. Keep the
/// triangles in view coordinates so hatch and image textures line up as
/// they would on the full path. The inscribed rim misses by < 0.04 px.
pub(super) fn fill_triangles(center: Vec2, region: &Region, inverse: bool) -> Vec<Triangle> {
    const SIDES: usize = 64;
    let (x, y) = (f64::from(center.x), f64::from(center.y));
    let bounds = Bounds {
        x0: x - RADIUS,
        x1: x + RADIUS,
        y0: y - RADIUS,
        y1: y + RADIUS,
    };
    let triangles = if inverse {
        region.outside(bounds)
    } else {
        region.covering(bounds)
    };
    let rim: [Point; SIDES] = std::array::from_fn(|i| {
        let (sin, cos) = (std::f64::consts::TAU * i as f64 / SIDES as f64).sin_cos();
        (x + RADIUS * cos, y + RADIUS * sin)
    });
    let cross =
        |a: Point, b: Point, p: Point| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let mut result = Vec::new();
    let mut polygon = Vec::with_capacity(SIDES + 3);
    let mut clipped = Vec::with_capacity(SIDES + 3);
    for triangle in triangles {
        let [a, b, c] = triangle;
        let area = cross(a, b, c);
        if area == 0.0 || !area.is_finite() {
            continue;
        }
        // A triangle inside the rim's inradius needs no clipping.
        if triangle
            .iter()
            .all(|&(px, py)| (px - x).hypot(py - y) <= RADIUS - 0.04)
        {
            result.push(triangle);
            continue;
        }
        // Clip the disc by the three half-planes of this triangle. The
        // inside edge is on the left or right according to its winding.
        polygon.clear();
        polygon.extend_from_slice(&rim);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let Some(mut start) = polygon.last().copied() else {
                break;
            };
            let mut ds = cross(u, v, start) * area.signum();
            clipped.clear();
            for &end in &polygon {
                let de = cross(u, v, end) * area.signum();
                if (ds < 0.0) != (de < 0.0) {
                    let t = ds / (ds - de);
                    clipped.push((
                        start.0 + t * (end.0 - start.0),
                        start.1 + t * (end.1 - start.1),
                    ));
                }
                if de >= 0.0 {
                    clipped.push(end);
                }
                start = end;
                ds = de;
            }
            std::mem::swap(&mut polygon, &mut clipped);
        }
        if polygon.len() >= 3 {
            for pair in polygon[1..].windows(2) {
                if cross(polygon[0], pair[0], pair[1]) != 0.0 {
                    result.push([polygon[0], pair[0], pair[1]]);
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::painting_tests::{frame, load, paths, screen};
    use crate::workbench::Workbench;
    use eframe::egui::{vec2, Shape, TextureId};
    use geo_app_core::properties::Field;

    #[test]
    fn trimmed_fill_and_its_complement_partition_the_disc() {
        let center = vec2(147.25, 82.75);
        let half = Region::closed(vec![
            (0.0, 0.0),
            (147.25, 0.0),
            (147.25, 150.0),
            (0.0, 150.0),
        ])
        .unwrap();
        for inverse in [false, true] {
            let triangles = fill_triangles(center, &half, inverse);
            let area: f64 = triangles
                .iter()
                .map(|&[a, b, c]| {
                    ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.0
                })
                .sum();
            assert!((area - std::f64::consts::PI * RADIUS.powi(2) / 2.0).abs() < 3.0);
            for (x, y) in triangles.into_iter().flatten() {
                let dx = x - f64::from(center.x);
                assert!(if inverse { dx >= -1e-8 } else { dx <= 1e-8 });
                assert!(dx.hypot(y - f64::from(center.y)) <= RADIUS + 1e-8);
            }
        }
    }

    #[test]
    fn trimmed_axes_have_no_drawable_and_the_other_path_keeps_its_hatch() {
        // GeoAxis reports AXIS, for which EuclidianDraw.newDrawable
        // returns null. DrawPoint.forceDraw still paints the other path.
        for axis in ["xAxis", "yAxis"] {
            let mut wb = Workbench::from_script(&format!(
                "k = Circle((0,0), 2)\nA = Intersect(k, {axis}, 1)"
            ))
            .unwrap();
            for (label, field, value) in [
                ("k", Field::FillOpacity, "40"),
                ("k", Field::FillType, "1"),
                ("A", Field::TrimmedLines, "true"),
            ] {
                wb.edit_property(&[label.to_owned()], field, value, None)
                    .unwrap();
            }
            let reopened = load(&wb.export_ggb(None).unwrap());
            for doc in [&wb, &reopened] {
                let c = doc.construction();
                assert!(!doc.is_drawn(c.id("k").unwrap()));
                let (x, y) = c.point(c.id("A").unwrap()).unwrap();
                let center = screen(x, y);
                let shapes = frame(doc);
                assert!(!shapes
                    .iter()
                    .any(|s| matches!(s, Shape::LineSegment { .. })));
                assert!(!paths(&shapes).is_empty());
                let mut plain = false;
                let mut hatched = false;
                for shape in &shapes {
                    let Shape::Mesh(mesh) = shape else { continue };
                    if mesh.texture_id == TextureId::default() {
                        plain = true;
                    } else {
                        hatched = true;
                    }
                    assert!(mesh
                        .vertices
                        .iter()
                        .all(|v| v.pos.distance(center) <= RADIUS as f32 + 0.01));
                }
                assert!(plain && hatched, "{axis} lost its fill");
            }
        }
    }
}
