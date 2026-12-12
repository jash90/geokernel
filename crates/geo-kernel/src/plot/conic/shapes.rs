// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/clipping/ArcClipper.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawConic.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::{ellipse_ranges, Eigen, FLATNESS};
use crate::plot::{Cutter, Frame, Path, PAD};

type Point = (f64, f64);

/// One Java2D cubic segment, including the point it starts from.
pub type Cubic = [Point; 4];

/// Consecutive cubics of a conic outline in screen pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct CubicPath {
    pub segments: Vec<Cubic>,
    pub closed: bool,
}

impl CubicPath {
    pub(super) fn screen(mut self, frame: &Frame) -> Self {
        for (x, y) in self.segments.iter_mut().flatten() {
            (*x, *y) = frame.world_to_screen(*x, *y);
        }
        self
    }
}

pub(super) fn ellipse(curve: &Eigen, a: f64, b: f64, frame: &Frame, margin: f64) -> Vec<CubicPath> {
    let big_radius = frame.width() + frame.height();
    if a.max(b) * frame.scale() < big_radius {
        return vec![ellipse_arc(curve, a, b, 0.0, TAU, true)];
    }

    // Arc2D angles are positive towards negative y in its local frame.
    let axis = Eigen {
        e1: curve.e1.map(|v| -v),
        ..*curve
    };
    let arcs = ellipse_ranges(&axis, a, b, &frame.visible(margin));
    arcs.into_iter()
        .map(|(start, end)| ellipse_arc(&axis, a, b, start, end, false))
        .collect()
}

fn ellipse_arc(curve: &Eigen, a: f64, b: f64, start: f64, end: f64, closed: bool) -> CubicPath {
    const ELLIPSE_CONTROL: f64 = 0.552_284_749_830_793_3;
    let count = ((end - start) / FRAC_PI_2).ceil() as usize;
    let sweep = (end - start) / count as f64;
    let control = if closed {
        ELLIPSE_CONTROL
    } else {
        4.0 / 3.0 * (sweep / 4.0).tan()
    };
    let mut segments = Vec::with_capacity(count);
    let at = |cos: f64, sin: f64| curve.at(a * cos, b * sin);
    let basis = |i: usize| {
        if closed {
            [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][i % 4]
        } else {
            let (sin, cos) = (start + i as f64 * sweep).sin_cos();
            (cos, sin)
        }
    };
    for i in 0..count {
        let ((c0, s0), (c1, s1)) = (basis(i), basis(i + 1));
        segments.push([
            at(c0, s0),
            at(c0 - control * s0, s0 + control * c0),
            at(c1 + control * s1, s1 - control * c1),
            at(c1, s1),
        ]);
    }
    CubicPath { segments, closed }
}

pub(super) fn parabola(curve: &Eigen, p: f64, frame: &Frame) -> CubicPath {
    let [x, y] = extent(curve, frame);
    let x_for_y = y * y / 2.0 / p;
    let (x, y) = if x > x_for_y {
        (x_for_y, y)
    } else {
        let i = (0.5 * (2.0 * x / p).sqrt()).ceil().max(2.0) * 2.0;
        (i * i / 2.0 * p, i * p)
    };
    let segments = vec![[
        curve.at(x, y),
        curve.at(-x / 3.0, y / 3.0),
        curve.at(-x / 3.0, -y / 3.0),
        curve.at(x, -y),
    ]];
    CubicPath {
        segments,
        closed: false,
    }
}

pub(super) fn hyperbola(curve: &Eigen, a: f64, b: f64, frame: &Frame, clip: &Frame) -> Vec<Path> {
    const BASE_POINTS: usize = 32;
    const MAX_POINTS: usize = 300;
    let x0 = extent(curve, frame)[0];
    if x0 <= a {
        return Vec::new();
    }
    let view = frame.visible(0.0);
    let widths = (x0 - a) / (view.xmax - view.xmin);
    let points = (BASE_POINTS + (widths as usize).min(MAX_POINTS) * 10).min(MAX_POINTS);
    let limit = ((x0 - a) / (x0 + a)).sqrt();
    let step = limit / (points - 1) as f64;
    let mut cutter = Cutter::new(clip);
    for sign in [1.0, -1.0] {
        let at = |i: isize| {
            let t = step * i as f64;
            let tsq = t * t;
            let denom = 1.0 - tsq;
            curve.at(sign * a * (1.0 + tsq) / denom, 2.0 * b * t / denom)
        };
        let last = (points - 1) as isize;
        cutter.move_to(at(-last));
        for i in (1 - last)..=last {
            cutter.line_to(at(i));
        }
    }
    cutter.finish()
}

/// The largest absolute local coordinate of a view corner on each axis.
fn extent(curve: &Eigen, frame: &Frame) -> [f64; 2] {
    let view = frame.visible(0.0);
    [curve.e0, curve.e1].map(|[dx, dy]| {
        let [cx, cy] = curve.b;
        [view.xmin, view.xmax]
            .into_iter()
            .flat_map(|x| [view.ymin, view.ymax].map(|y| ((x - cx) * dx + (y - cy) * dy).abs()))
            .fold(0.0, f64::max)
    })
}

/// The canvas painter needs line segments. Subdivide the source cubic only
/// where its control polygon reaches the clip area.
pub(super) fn flatten(shapes: &[CubicPath], frame: &Frame) -> Vec<Path> {
    let rect = frame.visible(PAD);
    let tolerance = FLATNESS / frame.scale();
    let mut cutter = Cutter::new(frame);
    for shape in shapes {
        if let Some(first) = shape.segments.first() {
            cutter.move_to(first[0]);
        }
        for &cubic in &shape.segments {
            let mut remaining = 8192;
            subdivide(&mut cutter, cubic, &rect, tolerance, 24, &mut remaining);
        }
    }
    cutter.finish()
}

fn subdivide(
    cutter: &mut Cutter<'_>,
    points: Cubic,
    rect: &crate::svg::View,
    tolerance: f64,
    depth: u8,
    remaining: &mut usize,
) {
    if points
        .iter()
        .any(|&(x, y)| !x.is_finite() || !y.is_finite())
        || points.iter().all(|p| p.0 < rect.xmin)
        || points.iter().all(|p| p.0 > rect.xmax)
        || points.iter().all(|p| p.1 < rect.ymin)
        || points.iter().all(|p| p.1 > rect.ymax)
    {
        cutter.move_to(points[3]);
        return;
    }
    let [a, b, c, d] = points;
    let chord = (d.0 - a.0, d.1 - a.1);
    let len = chord.0.hypot(chord.1);
    let close = |p: Point| {
        let delta = (p.0 - a.0, p.1 - a.1);
        let unit = (chord.0 / len, chord.1 / len);
        let along = (delta.0 * unit.0 + delta.1 * unit.1).clamp(0.0, len);
        (delta.0 - along * unit.0).hypot(delta.1 - along * unit.1) <= tolerance
    };
    if depth == 0 || *remaining == 0 || (len > 0.0 && close(b) && close(c)) {
        cutter.line_to(d);
        return;
    }
    let mid = |p: Point, q: Point| (p.0.midpoint(q.0), p.1.midpoint(q.1));
    let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
    let (abc, bcd) = (mid(ab, bc), mid(bc, cd));
    let center = mid(abc, bcd);
    if center == a && center == d {
        cutter.line_to(d);
        return;
    }
    *remaining -= 1;
    subdivide(
        cutter,
        [a, ab, abc, center],
        rect,
        tolerance,
        depth - 1,
        remaining,
    );
    subdivide(
        cutter,
        [center, bcd, cd, d],
        rect,
        tolerance,
        depth - 1,
        remaining,
    );
}
