//! Drawing primitives for property-controlled points and strokes.

use eframe::egui::{vec2, Color32, Painter, Pos2, Shape, Stroke, Vec2};

// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawAngle.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

/// `DrawAngle.MAX_TICK_DISTANCE`: ticks further apart than this move to
/// the middle of the angle.
const MAX_TICK_DISTANCE: f64 = std::f64::consts::PI / 12.0;

/// The decoration of an angle on its sector (`DrawAngle.update`): two or
/// three arcs inside its own, one to three ticks across it, or an arrow on
/// it. Only the arcs use the angle's line type. `at` places a point at a world
/// angle and a distance in points from the vertex; `radius` is the arc's
/// radius in points and `(xscale, yscale)` the scales of the view.
#[allow(clippy::too_many_arguments)]
pub(super) fn angle_marks(
    painter: &Painter,
    at: &impl Fn(f64, f32) -> Pos2,
    start: f64,
    sweep: f64,
    radius: f64,
    thickness: i32,
    (stroke, line_type): (Stroke, i32),
    fill: Color32,
    (xscale, yscale): (f64, f64),
    decoration: u8,
) {
    if radius <= 0.0 {
        return;
    }
    let vertex = at(0.0, 0.0);
    let mid = start + sweep / 2.0;
    match decoration {
        1 | 2 => {
            let step = 4.0 + f64::from(thickness) / 2.0;
            for k in 1..=usize::from(decoration) {
                let r = radius - k as f64 * step;
                let n = (sweep / 0.25).ceil().max(1.0) as usize;
                let points = (0..=n)
                    .map(|i| at(start + sweep * i as f64 / n as f64, r as f32))
                    .collect();
                super::dash::path(painter, points, false, stroke, line_type);
            }
        }
        3..=5 => {
            let max = MAX_TICK_DISTANCE;
            let angles = match decoration {
                3 => vec![mid],
                // Two ticks at two and three fifths, three at three and
                // five eighths and in the middle; or around the middle
                // once they would be further apart than the maximum.
                4 => {
                    let (a, b) = (start + 2.0 * sweep / 5.0, start + 3.0 * sweep / 5.0);
                    if (b - a).abs() > max {
                        vec![mid - max / 2.0, mid + max / 2.0]
                    } else {
                        vec![a, b]
                    }
                }
                _ => {
                    let (a, b) = (start + 3.0 * sweep / 8.0, start + 5.0 * sweep / 8.0);
                    let mut angles = if (b - a).abs() > 2.0 * max {
                        vec![mid - max, mid + max]
                    } else {
                        vec![a, b]
                    };
                    angles.push(mid);
                    angles
                }
            };
            let length = 2.5 + f64::from(thickness) / 4.0;
            let ratio = yscale / xscale;
            let (across, along) = (1.0 / ratio.max(1.0), ratio.min(1.0));
            for &direction in &angles {
                let (sin, cos) = direction.sin_cos();
                let end = |distance: f64| {
                    vertex
                        + vec2(
                            (cos * distance * across) as f32,
                            -(sin * distance * along) as f32,
                        )
                };
                painter.line_segment([end(radius - length), end(radius + length)], stroke);
            }
        }
        6 | 7 => {
            // The arrow sits on the arc at the arm the angle is measured
            // towards, turned back a little along the arc.
            let clockwise = decoration == 7;
            let turn = 8.0 / radius;
            let (arm, turned) = if clockwise {
                (start, start + turn)
            } else {
                (start + sweep, start + sweep - turn)
            };
            let direction = |angle: f64| {
                let (sin, cos) = angle.sin_cos();
                (cos, sin)
            };
            let n2 = direction(arm);
            let n = direction(turned);
            let v = if clockwise { (-n.1, n.0) } else { (n.1, -n.0) };
            let size = (4.0 + f64::from(thickness) / 4.0) * 0.9;
            // World lengths to points, each axis with its own scale.
            let scale = xscale.recip().min(yscale.recip());
            let (kx, ky) = (scale * xscale, scale * yscale);
            let by = |(x, y): (f64, f64), length: f64| {
                Vec2::new((x * length * kx) as f32, -(y * length * ky) as f32)
            };
            let tip = vertex + by(n2, radius);
            let base = by(n, size);
            let side = by(v, 3.0 * size);
            painter.add(Shape::convex_polygon(
                vec![tip, tip + base + side, tip - base + side],
                fill,
                Stroke::NONE,
            ));
        }
        _ => {}
    }
}

pub(super) fn point(painter: &Painter, pos: Pos2, color: Color32, radius: f32, style: i32) {
    let stroke = Stroke::new(1.0, color);
    let p = |x, y| pos + vec2(x, y) * radius;
    let polygon = |vertices: Vec<Pos2>, fill| {
        painter.add(Shape::convex_polygon(vertices, fill, stroke));
    };
    match style {
        1 => {
            painter.line_segment([p(-0.7, -0.7), p(0.7, 0.7)], stroke);
            painter.line_segment([p(-0.7, 0.7), p(0.7, -0.7)], stroke);
        }
        2 => {
            painter.circle_stroke(pos, radius, stroke);
        }
        3 => {
            painter.line_segment([p(-1.0, 0.0), p(1.0, 0.0)], stroke);
            painter.line_segment([p(0.0, -1.0), p(0.0, 1.0)], stroke);
        }
        4 | 5 => polygon(
            vec![p(0.0, -1.0), p(1.0, 0.0), p(0.0, 1.0), p(-1.0, 0.0)],
            if style == 4 {
                color
            } else {
                Color32::TRANSPARENT
            },
        ),
        6..=9 => {
            let rotate = |x: f32, y: f32| match style {
                7 => p(-x, -y),
                8 => p(-y, x),
                9 => p(y, -x),
                _ => p(x, y),
            };
            polygon(
                vec![rotate(0.0, -1.0), rotate(0.87, 0.5), rotate(-0.87, 0.5)],
                color,
            );
        }
        10 => {
            painter.circle_filled(pos, radius, color);
        }
        _ => super::point_shape(painter, pos, color, radius),
    }
}

pub(crate) fn line(painter: &Painter, points: [Pos2; 2], stroke: Stroke, style: i32) {
    let width = stroke.width;
    let (dash, gap) = match style {
        10 => (4.0 + width, 4.0),
        15 => (8.0 + width, 8.0),
        20 => (width, 3.0),
        30 => (8.0 + width, 4.0),
        _ => {
            if super::RASTER_DETAIL.get() {
                crate::raster::coverage::segment(painter, points, stroke);
            } else {
                painter.line_segment(points, stroke);
            }
            return;
        }
    };
    let [a, b] = points;
    let delta = b - a;
    if !delta.is_finite() || delta == Vec2::ZERO {
        return;
    }
    let rect = painter.clip_rect();
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for (start, step, min, max) in [
        (a.x, delta.x, rect.min.x, rect.max.x),
        (a.y, delta.y, rect.min.y, rect.max.y),
    ] {
        if step == 0.0 {
            if !(min..=max).contains(&start) {
                return;
            }
        } else {
            let first = (min - start) / step;
            let last = (max - start) / step;
            lo = lo.max(first.min(last));
            hi = hi.min(first.max(last));
        }
    }
    if lo >= hi {
        return;
    }
    let range = [a + delta * lo, a + delta * hi];
    let length = range[0].distance(range[1]);
    if !length.is_finite() {
        return;
    }
    // Keep even a very large view within a fixed subdivision allowance.
    let scale = (length / (128.0 * (dash + gap))).max(1.0);
    if style == 30 {
        let mut shapes = Vec::new();
        Shape::dashed_line_many_with_offset(
            &range,
            stroke,
            &[dash * scale, width * scale],
            &[gap * scale, gap * scale],
            0.0,
            &mut shapes,
        );
        painter.extend(shapes);
    } else {
        painter.extend(Shape::dashed_line(
            &range,
            stroke,
            dash * scale,
            gap * scale,
        ));
    }
}

/// The half size of a square or diamond end (`DrawSegmentWithEndings`):
/// the line thickness, twice the stroke width.
fn end_size(stroke: Stroke) -> f32 {
    2.0 * stroke.width
}

/// The ends of a segment with the line taken out of its outlined squares
/// and diamonds, as the reference subtracts the end shapes from the line.
pub(super) fn trimmed_segment(
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    ends: [Option<u8>; 2],
) -> [Pos2; 2] {
    let d = b - a;
    let length = d.length();
    if length == 0.0 || !length.is_finite() {
        return [a, b];
    }
    let unit = d / length;
    let cut = |style: Option<u8>| match style {
        Some(8) => end_size(stroke),
        Some(10) => end_size(stroke) + DIAMOND_GROWTH,
        _ => 0.0,
    };
    let (start, end) = (cut(ends[0]), cut(ends[1]));
    if start + end >= length {
        return [a, a];
    }
    [a + unit * start, b - unit * end]
}

/// How far the tips of a diamond end reach beyond its size: the outline of
/// half a pixel the reference adds to the path, at a corner of 45 degrees.
const DIAMOND_GROWTH: f32 = 0.25 * std::f32::consts::SQRT_2;

/// `SegmentStyle` 8 to 11: a square of twice the line thickness turned
/// with the segment, or a diamond with its tips on the line, outlined in
/// the undashed stroke (8, 10) or filled (9, 11).
fn square_or_diamond(painter: &Painter, at: Pos2, unit: Vec2, stroke: Stroke, style: u8) {
    let normal = vec2(-unit.y, unit.x);
    let size = end_size(stroke);
    let corners = if style <= 9 {
        [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .map(|(u, v)| at + (unit * u + normal * v) * size)
    } else {
        let tip = size + DIAMOND_GROWTH;
        [unit, normal, -unit, -normal].map(|d| at + d * tip)
    };
    let fill = if style % 2 == 1 {
        stroke.color
    } else {
        Color32::TRANSPARENT
    };
    let outline = if style % 2 == 1 { Stroke::NONE } else { stroke };
    painter.add(Shape::convex_polygon(corners.to_vec(), fill, outline));
}

pub(super) fn segment_marks(
    painter: &Painter,
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    ends: [Option<u8>; 2],
    decoration: u8,
) {
    let d = b - a;
    let length = d.length();
    if length == 0.0 || !length.is_finite() {
        return;
    }
    let unit = d / length;
    let normal = vec2(-unit.y, unit.x);
    let radius = stroke.width.clamp(1.0, 5.0) + 3.0;
    for (style, point, forward) in [(ends[0], a, unit), (ends[1], b, -unit)] {
        let Some(style) = style else { continue };
        let left = point + normal * radius;
        let right = point - normal * radius;
        let base = forward * (1.5 * radius);
        match style {
            1 => {
                painter.line_segment([left, right], stroke);
            }
            2 => {
                painter.add(Shape::line(vec![left + base, point, right + base], stroke));
            }
            3 => {
                painter.add(Shape::line(vec![left, point + base, right], stroke));
            }
            4 | 5 => {
                painter.add(Shape::convex_polygon(
                    vec![point, left + base, right + base],
                    if style == 5 {
                        stroke.color
                    } else {
                        Color32::TRANSPARENT
                    },
                    stroke,
                ));
            }
            6 => {
                painter.circle_stroke(point, radius, stroke);
            }
            7 => {
                painter.circle_filled(point, radius, stroke.color);
            }
            8..=11 => square_or_diamond(painter, point, unit, stroke, style),
            _ => {}
        }
    }
    let count = match decoration {
        1..=3 => decoration,
        4..=6 => decoration - 3,
        _ => 0,
    };
    for i in 0..count {
        let mid = a + d * 0.5 + unit * ((f32::from(i) - 0.5 * f32::from(count - 1)) * 6.0);
        let left = mid + normal * radius;
        let right = mid - normal * radius;
        if decoration < 4 {
            painter.line_segment([left, right], stroke);
        } else {
            painter.add(Shape::line(vec![left, mid + unit * radius, right], stroke));
        }
    }
}
