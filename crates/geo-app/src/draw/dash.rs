//! Strokes with a line type (`<lineStyle type=>`) along any polyline.

// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianStatic.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use eframe::egui::{vec2, Painter, Pos2, Rect, Shape, Stroke};

/// The most dashes one path is drawn with: a longer pattern is stretched.
const MAX_DASHES: f32 = 2048.0;

/// The dash, space, dash and space of a line type (`EuclidianStatic.
/// getStroke`); `None` for a full line.
fn pattern(style: i32, width: f32) -> Option<[f32; 4]> {
    Some(match style {
        10 => [4.0 + width, 4.0, 4.0 + width, 4.0],
        15 => [8.0 + width, 8.0, 8.0 + width, 8.0],
        20 => [width, 3.0, width, 3.0],
        30 => [8.0 + width, 4.0, width, 4.0],
        _ => return None,
    })
}

/// Whether `style` is drawn with gaps.
pub(super) fn is_dashed(style: i32) -> bool {
    pattern(style, 0.0).is_some()
}

/// A clipped straight border needs only fixed-size segments for its dashes.
pub(super) fn inequality_border(
    painter: &Painter,
    points: [Pos2; 2],
    stroke: Stroke,
    strict: bool,
) {
    if !strict {
        painter.line_segment(points, stroke);
        return;
    }
    let length = points[0].distance(points[1]);
    if stroke.is_empty() || !length.is_finite() {
        return;
    }
    let [dash, gap, ..] = pattern(10, stroke.width).expect("short dashes");
    let scale = (length / ((dash + gap) * MAX_DASHES)).max(1.0);
    painter.extend(Shape::dashed_line(
        &points,
        stroke,
        dash * scale,
        gap * scale,
    ));
}

/// Strokes the polyline `points`, closed or not, with the line type `style`.
pub(super) fn path(painter: &Painter, points: Vec<Pos2>, closed: bool, stroke: Stroke, style: i32) {
    if let [a, b] = points.as_slice() {
        if a == b && a.is_finite() {
            if !stroke.is_empty() {
                painter.circle_filled(*a, stroke.width / 2.0, stroke.color);
            }
            return;
        }
    }
    let Some(pattern) = pattern(style, stroke.width) else {
        painter.add(if closed {
            Shape::closed_line(points, stroke)
        } else {
            Shape::line(points, stroke)
        });
        return;
    };
    if stroke.is_empty() || points.iter().any(|at| !at.is_finite()) {
        return;
    }
    let clip = painter.clip_rect().expand(stroke.width);
    let end = closed.then(|| points.first().copied()).flatten();
    let corners = || points.iter().copied().chain(end);
    let dashes = dashes(corners, clip, pattern);
    painter.extend(dashes.into_iter().map(|dash| Shape::line(dash, stroke)));
}

/// The dashes of the path through `corners` that touch `clip`. The pattern
/// starts anew at the first corner.
fn dashes<I: Iterator<Item = Pos2>>(
    corners: impl Fn() -> I,
    clip: Rect,
    pattern: [f32; 4],
) -> Vec<Vec<Pos2>> {
    let legs = || corners().zip(corners().skip(1));
    let visible: f32 = legs()
        .filter_map(|(a, b)| clipped(a, b, clip).map(|(lo, hi)| (hi - lo) * a.distance(b)))
        .sum();
    let period: f32 = pattern.iter().sum();
    let scale = (2.0 * visible / (period * MAX_DASHES)).max(1.0);
    let pattern = pattern.map(|length| f64::from(length * scale));
    let period: f64 = pattern.iter().sum();
    if !(period > 0.0 && period.is_finite()) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut dash: Vec<Pos2> = Vec::new();
    let mut flush = |dash: &mut Vec<Pos2>| {
        let dash = std::mem::take(dash);
        if dash.len() >= 2 {
            out.push(dash);
        }
    };
    let mut walked = 0.0_f64;
    for (a, b) in legs() {
        let length = f64::from(a.distance(b));
        let start = walked;
        walked += length;
        let Some((lo, hi)) = clipped(a, b, clip).filter(|_| length > 0.0) else {
            flush(&mut dash);
            continue;
        };
        if lo > 0.0 {
            flush(&mut dash);
        }
        let at = |s: f64| a + (b - a) * ((s / length) as f32);
        let (mut s, stop) = (f64::from(lo) * length, f64::from(hi) * length);
        let mut phase = (start + s).rem_euclid(period);
        let mut part = 0;
        while part < 3 && phase >= pattern[part] {
            phase -= pattern[part];
            part += 1;
        }
        let mut left = (pattern[part] - phase).max(0.0);
        loop {
            let next = (s + left).min(stop);
            if part % 2 == 0 {
                if dash.is_empty() {
                    dash.push(at(s));
                }
                dash.push(at(next));
            }
            if s + left > stop {
                break;
            }
            if part % 2 == 0 {
                flush(&mut dash);
            }
            s = next;
            part = (part + 1) % 4;
            left = pattern[part];
            if s >= stop {
                break;
            }
        }
        if hi < 1.0 {
            flush(&mut dash);
        }
    }
    flush(&mut dash);
    out
}

/// The part of the segment from `a` to `b` inside `clip`, as fractions of it.
fn clipped(a: Pos2, b: Pos2, clip: Rect) -> Option<(f32, f32)> {
    let d = b - a;
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for (start, step, min, max) in [
        (a.x, d.x, clip.min.x, clip.max.x),
        (a.y, d.y, clip.min.y, clip.max.y),
    ] {
        if step == 0.0 {
            if !(min..=max).contains(&start) {
                return None;
            }
        } else {
            let (first, last) = ((min - start) / step, (max - start) / step);
            lo = lo.max(first.min(last));
            hi = hi.min(first.max(last));
        }
    }
    (lo < hi).then_some((lo, hi))
}

/// The outline of an ellipse as a closed polyline, a quarter of a pixel off
/// at most.
pub(super) fn ellipse(center: Pos2, rx: f32, ry: f32) -> Vec<Pos2> {
    ellipse_with_error(center, rx, ry, 0.25)
}

/// A path accurate enough to use for both the stroke and its antialiased fill.
pub(super) fn ellipse_with_error(center: Pos2, rx: f32, ry: f32, error: f32) -> Vec<Pos2> {
    let r = rx.max(ry).max(0.5);
    let step = 2.0 * (1.0 - error / r).clamp(-1.0, 1.0).acos();
    let n = (std::f32::consts::TAU / step).ceil().clamp(12.0, 2048.0) as usize;
    (0..n)
        .map(|i| {
            let (sin, cos) = (std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
            center + vec2(rx * cos, -ry * sin)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn at(points: &[(f32, f32)], clip: Rect, style: i32) -> Vec<Vec<Pos2>> {
        let points: Vec<Pos2> = points.iter().map(|&(x, y)| pos2(x, y)).collect();
        dashes(
            || points.iter().copied(),
            clip,
            pattern(style, 2.0).unwrap(),
        )
    }

    const AREA: Rect = Rect {
        min: Pos2::ZERO,
        max: pos2(100.0, 100.0),
    };

    #[test]
    fn a_dash_goes_round_a_corner_and_a_gap_stays_empty() {
        // dashes of 6 and gaps of 4
        let got = at(&[(0.0, 0.0), (13.0, 0.0), (13.0, 20.0)], AREA, 10);
        assert_eq!(got[0], [pos2(0.0, 0.0), pos2(6.0, 0.0)]);
        assert_eq!(got[1], [pos2(10.0, 0.0), pos2(13.0, 0.0), pos2(13.0, 3.0)]);
        assert_eq!(got[2][0], pos2(13.0, 7.0));
    }

    #[test]
    fn a_path_outside_the_area_costs_nothing_and_keeps_its_phase() {
        let far = at(&[(-1e7, 50.0), (1e7, 50.0)], AREA, 10);
        assert!(far.len() <= 12, "{}", far.len());
        assert!(far.iter().flatten().all(|q| (-0.5..=100.5).contains(&q.x)));
        assert!(at(&[(0.0, -5.0), (100.0, -5.0)], AREA, 10).is_empty());
    }

    #[test]
    fn a_long_path_has_a_bounded_number_of_dashes() {
        let zigzag: Vec<(f32, f32)> = (0..20_000)
            .map(|i| (if i % 2 == 0 { 0.0 } else { 100.0 }, (i % 100) as f32))
            .collect();
        for style in [10, 15, 20, 30] {
            assert!(at(&zigzag, AREA, style).len() as f32 <= MAX_DASHES + 2.0);
        }
    }
}
