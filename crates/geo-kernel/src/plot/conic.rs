// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawConic.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! GeoGebra conic outlines in a frame, with cubic paths tessellated for the canvas.

use std::f64::consts::TAU;

use super::{inside, Cutter, Frame, Path, PAD};
use crate::algo::conic_nd::{ConicData, ConicType};
use crate::svg::View;

mod shapes;
pub use shapes::{Cubic, CubicPath};

/// `DrawConic.HUGE_RADIUS`: an ellipse whose half axis is longer than this
/// many pixels, or a parabola whose parameter is larger than this, is not
/// drawn.
pub const HUGE_RADIUS: f64 = 1e12;

/// How far, in pixels, a chord may run from the curve.
pub const FLATNESS: f64 = 0.15;

/// How far beyond the cut rectangle, in pixels, the visible ranges reach,
/// so that rounding in the crossings never loses a piece of the curve
/// inside: the final cut is done point by point.
const RANGE_MARGIN: f64 = 2.0 * PAD;

/// A conic as it is drawn: polylines in screen pixels, the single point of
/// a conic that is one point, the dot of an ellipse smaller than a pixel,
/// and where its label goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plot {
    pub paths: Vec<Path>,
    pub cubics: Vec<CubicPath>,
    pub point: Option<(f64, f64)>,
    /// An ellipse too small to show a chord: `DrawConic` still strokes its
    /// shape, which is a dot of the line width.
    pub dot: Option<(f64, f64)>,
    pub label: Option<(f64, f64)>,
}

/// The conic `d` on the area `frame` describes.
pub fn plot(d: &ConicData, frame: &Frame) -> Plot {
    plot_for_area(d, frame, frame)
}

/// Shapes for the visible area and the frame used by the canvas cache.
pub fn plot_for_area(d: &ConicData, area: &Frame, frame: &Frame) -> Plot {
    let scale = area.scale();
    if !(d.defined && scale.is_finite() && scale > 0.0 && finite_data(d)) {
        return Plot::default();
    }
    let curve = Eigen::new(d);
    let mut out = Plot::default();
    match d.ty {
        ConicType::Circle | ConicType::Ellipse => {
            let [a, b] = d.half_axes;
            if a * scale > HUGE_RADIUS || b * scale > HUGE_RADIUS || !(a > 0.0 && b > 0.0) {
                return out;
            }
            let circle_axes = Eigen {
                b: curve.b,
                e0: [1.0, 0.0],
                e1: [0.0, 1.0],
            };
            let axes = if d.ty == ConicType::Circle {
                &circle_axes
            } else {
                &curve
            };
            if a.max(b) * scale >= 1.0 {
                let shapes = shapes::ellipse(axes, a, b, frame, 5.0);
                set_cubics(&mut out, shapes, frame);
            }
            if out.paths.is_empty() && a.max(b) * scale < 1.0 {
                let [mx, my] = d.midpoint;
                if inside(&frame.visible(PAD), (mx, my)) {
                    out.dot = Some(frame.world_to_screen(mx, my));
                }
            }
            out.label = label_of(d, &curve, frame);
        }
        ConicType::Hyperbola => {
            let [a, b] = d.half_axes;
            if !(a > 0.0 && b > 0.0) {
                return out;
            }
            out.paths = shapes::hyperbola(&curve, a, b, area, frame);
            out.label = label_of(d, &curve, frame);
        }
        ConicType::Parabola => {
            let p = d.p;
            if p > HUGE_RADIUS || p.is_nan() || p <= 0.0 {
                return out;
            }
            let shape = shapes::parabola(&curve, p, area);
            set_cubics(&mut out, vec![shape], frame);
            out.label = label_of(d, &curve, frame);
        }
        ConicType::IntersectingLines | ConicType::ParallelLines | ConicType::DoubleLine => {
            // `DrawConic` hands these to `DrawLine`; a double line is one
            // line drawn twice, so it is drawn once.
            let count = if d.ty == ConicType::DoubleLine { 1 } else { 2 };
            for l in &d.lines[..count] {
                out.paths.extend(line_paths(*l, frame));
            }
            out.label = line_labels(d, frame, [1.0, 0.0, 1.0, 0.0], [None; 2])
                .into_iter()
                .flatten()
                .next();
        }
        ConicType::SinglePoint => {
            // `DrawConic` draws it with a `DrawPoint`.
            let [x, y] = d.midpoint;
            if inside(&frame.visible(PAD), (x, y)) {
                out.point = Some(frame.world_to_screen(x, y));
            }
        }
        ConicType::Empty | ConicType::NotClassified => {}
    }
    out
}

fn set_cubics(out: &mut Plot, shapes: Vec<CubicPath>, frame: &Frame) {
    out.paths = shapes::flatten(&shapes, frame);
    if !out.paths.is_empty() {
        out.cubics = shapes
            .into_iter()
            .map(|shape| shape.screen(frame))
            .collect();
    }
}

/// Where [`plot`] puts the label of `d` in `frame`, without plotting it:
/// the label of a conic other than a pair of lines is a point of the plane
/// (`DrawConic`), so a drawing kept from another frame can be labelled for
/// this one.
pub fn label(d: &ConicData, frame: &Frame) -> Option<(f64, f64)> {
    let scale = frame.scale();
    if !(d.defined && scale.is_finite() && scale > 0.0 && finite_data(d)) {
        return None;
    }
    match d.ty {
        ConicType::IntersectingLines | ConicType::ParallelLines | ConicType::DoubleLine => {
            line_labels(d, frame, [1.0, 0.0, 1.0, 0.0], [None; 2])
                .into_iter()
                .flatten()
                .next()
        }
        _ => label_of(d, &Eigen::new(d), frame),
    }
}

/// The label of a circle, ellipse, hyperbola or parabola that [`plot`]
/// draws; `None` for one it does not draw and for other types.
fn label_of(d: &ConicData, curve: &Eigen, frame: &Frame) -> Option<(f64, f64)> {
    let scale = frame.scale();
    match d.ty {
        ConicType::Circle | ConicType::Ellipse => {
            let [a, b] = d.half_axes;
            if a * scale > HUGE_RADIUS || b * scale > HUGE_RADIUS || !(a > 0.0 && b > 0.0) {
                return None;
            }
            Some(if d.ty == ConicType::Circle {
                // `DrawConic.updateCircle`, in screen pixels.
                let (mx, my) = frame.world_to_screen(d.midpoint[0], d.midpoint[1]);
                let r = a * scale;
                (java_int(mx - r / 2.0), java_int(my - r * 0.85) + 20.0)
            } else {
                // `DrawConic.updateEllipse`.
                curve.label(frame, -a / 2.0, b * 0.85 - 20.0 / scale)
            })
        }
        ConicType::Hyperbola => {
            let [a, b] = d.half_axes;
            // `DrawConic.updateHyperbolaLabelCoords`.
            (a > 0.0 && b > 0.0).then(|| curve.label(frame, 2.0 * a, 1.7 * b - 20.0 / scale))
        }
        ConicType::Parabola => {
            let p = d.p;
            // `DrawConic.updateParabolaLabelCoords`.
            (!(p > HUGE_RADIUS || p.is_nan() || p <= 0.0))
                .then(|| curve.label(frame, 2.0 * p, 2.0 * p - 20.0 / scale))
        }
        _ => None,
    }
}

/// The two component labels of a degenerate conic, from `DrawLine`.
/// The affine maps frame pixels to the canvas, per axis.
pub fn line_labels(
    d: &ConicData,
    frame: &Frame,
    [kx, dx, ky, dy]: [f64; 4],
    previous: [Option<(f64, f64)>; 2],
) -> [Option<(f64, f64)>; 2] {
    let count = match d.ty {
        ConicType::DoubleLine => 1,
        ConicType::IntersectingLines | ConicType::ParallelLines => 2,
        _ => return [None; 2],
    };
    if !d.defined || !finite_data(d) {
        return [None; 2];
    }
    let (x, y) = frame.world_to_screen(0.0, 0.0);
    let zero = (kx * x + dx, ky * y + dy);
    let scale = (kx * frame.scale(), ky * frame.scale());
    let size = (frame.width(), frame.height());
    let mut labels = [None; 2];
    for i in 0..count {
        labels[i] = line_label(d.lines[i], zero, scale, size, previous[i]);
    }
    labels
}

fn line_label(
    [a, b, c]: [f64; 3],
    (ox, oy): (f64, f64),
    (sx, sy): (f64, f64),
    (width, height): (f64, f64),
    previous: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    #[derive(Clone, Copy)]
    enum Edge {
        Left,
        Right,
        Top,
        Bottom,
    }
    use Edge::*;

    const CLIP: f64 = 5.0;
    let (a, b) = (a / sx, b / sy);
    let (xmin, ymin, xmax, ymax) = (-CLIP, -CLIP, width + CLIP, height + CLIP);
    let shallow = a.abs() < b.abs();
    let (slope, first, second, edges) = if shallow {
        let k = a / b;
        let z = oy + c / b - k * ox;
        (k, (xmin, k * xmin + z), (xmax, k * xmax + z), [Left, Right])
    } else {
        let k = b / a;
        let z = ox - c / a - k * oy;
        (k, (k * ymax + z, ymax), (k * ymin + z, ymin), [Bottom, Top])
    };
    if ![first.0, first.1, second.0, second.1]
        .iter()
        .all(|v| v.is_finite())
    {
        return None;
    }
    super::cut(
        first,
        second,
        &View {
            xmin: 0.0,
            ymin: 0.0,
            xmax: width,
            ymax: height,
        },
    )?;
    let (first, second, moved_first, moved_second) = super::cut(
        first,
        second,
        &View {
            xmin,
            ymin,
            xmax,
            ymax,
        },
    )?;
    let old = previous.unwrap_or_default();
    let distance = |p: (f64, f64)| (old.0 - p.0).abs() + (old.1 - p.1).abs();
    let (p, edge, moved) = if distance(first) > distance(second) {
        (second, edges[1], moved_second)
    } else {
        (first, edges[0], moved_first)
    };
    let edge = if !moved {
        edge
    } else if shallow {
        if p.1 == ymin {
            Top
        } else {
            Bottom
        }
    } else if p.0 == xmin {
        Left
    } else {
        Right
    };
    let (x, y) = (java_int(p.0), java_int(p.1));
    let offset = java_int(16.0 * slope);
    let vertical = if 2.0 * y < height { 16.0 } else { -8.0 };
    let horizontal = if 2.0 * x < width { 8.0 } else { -16.0 };
    Some(match edge {
        Left => (5.0, y + vertical + offset),
        Right => (width - 15.0, y + vertical - offset),
        Top => (x + horizontal + offset, 15.0),
        Bottom => (x + horizontal - offset, height - 5.0),
    })
}

/// Java's `(int)` of a double: towards zero, saturating, `NaN` to 0.
/// Whether an open conic (hyperbola or parabola) has any part near the
/// frame. Such a curve cannot lie inside a rectangle, so it reaches the
/// rectangle exactly when it crosses one of its edges: on each edge the
/// equation is a quadratic in the edge parameter. Nothing is allocated, so
/// the test can run every frame. Other types answer `true`; their bounds are
/// cheaper to test from outside.
pub fn reaches(d: &ConicData, frame: &Frame) -> bool {
    if !matches!(d.ty, ConicType::Hyperbola | ConicType::Parabola) {
        return true;
    }
    let scale = frame.scale();
    if !(d.defined && scale.is_finite() && scale > 0.0) {
        return false;
    }
    let r = frame.visible(RANGE_MARGIN);
    let m = d.matrix;
    let q = |x: f64, y: f64| {
        m[0] * x * x + m[1] * y * y + m[2] + 2.0 * (m[3] * x * y + m[4] * x + m[5] * y)
    };
    let corners = [
        (r.xmin, r.ymin),
        (r.xmax, r.ymin),
        (r.xmax, r.ymax),
        (r.xmin, r.ymax),
    ];
    (0..4).any(|i| {
        let ((x0, y0), (x1, y1)) = (corners[i], corners[(i + 1) % 4]);
        // q along the edge: a t² + b t + c for t in [0, 1].
        let (c, end, mid) = (q(x0, y0), q(x1, y1), q(0.5 * (x0 + x1), 0.5 * (y0 + y1)));
        let a = 2.0 * (end + c) - 4.0 * mid;
        let b = end - c - a;
        let t = -b / (2.0 * a);
        let low = if a != 0.0 && t > 0.0 && t < 1.0 {
            (a * t + b) * t + c
        } else {
            c
        };
        // Anything not finite is kept: the cull must never hide a curve.
        !(c.is_finite() && end.is_finite() && low.is_finite())
            || c.signum() != end.signum()
            || c == 0.0
            || end == 0.0
            || low.signum() != c.signum()
            || low == 0.0
    })
}

fn java_int(v: f64) -> f64 {
    (v as i32) as f64
}

fn finite_data(d: &ConicData) -> bool {
    d.half_axes.iter().all(|v| v.is_finite())
        && d.midpoint.iter().all(|v| v.is_finite())
        && d.eigenvec.iter().flatten().all(|v| v.is_finite())
        && d.p.is_finite()
}

/// The eigenvector system of a conic: `(u, v)` stands for the point
/// `midpoint + u e0 + v e1`.
#[derive(Clone, Copy)]
pub(crate) struct Eigen {
    pub(crate) b: [f64; 2],
    pub(crate) e0: [f64; 2],
    pub(crate) e1: [f64; 2],
}

impl Eigen {
    fn new(d: &ConicData) -> Eigen {
        Eigen {
            b: d.midpoint,
            e0: d.eigenvec[0],
            e1: d.eigenvec[1],
        }
    }

    #[inline]
    pub(crate) fn at(&self, u: f64, v: f64) -> (f64, f64) {
        (
            self.b[0] + u * self.e0[0] + v * self.e1[0],
            self.b[1] + u * self.e0[1] + v * self.e1[1],
        )
    }

    fn label(&self, frame: &Frame, u: f64, v: f64) -> (f64, f64) {
        let (x, y) = self.at(u, v);
        let (sx, sy) = frame.world_to_screen(x, y);
        (java_int(sx), java_int(sy))
    }

    /// The four sides of `r` as lines `alpha u + beta v = gamma`.
    fn sides(&self, r: &View) -> [(f64, f64, f64); 4] {
        let (bx, by) = (self.b[0], self.b[1]);
        [
            (self.e0[0], self.e1[0], r.xmin - bx),
            (self.e0[0], self.e1[0], r.xmax - bx),
            (self.e0[1], self.e1[1], r.ymin - by),
            (self.e0[1], self.e1[1], r.ymax - by),
        ]
    }
}

/// The parameter ranges of `t` in `[0, 2pi]` for which the ellipse
/// `(a cos t, b sin t)` lies inside `r`, in increasing order.
pub(crate) fn ellipse_ranges(curve: &Eigen, a: f64, b: f64, r: &View) -> Vec<(f64, f64)> {
    let mut cuts: Vec<f64> = Vec::with_capacity(8);
    for (alpha, beta, gamma) in curve.sides(r) {
        // alpha a cos t + beta b sin t = R cos(t - phi)
        let (p, q) = (alpha * a, beta * b);
        let big_r = p.hypot(q);
        if big_r.is_nan() || big_r <= 0.0 || gamma.abs() > big_r {
            continue;
        }
        let phi = q.atan2(p);
        let half = (big_r * big_r - gamma * gamma).max(0.0).sqrt().atan2(gamma);
        for t in [phi - half, phi + half] {
            cuts.push(t.rem_euclid(TAU));
        }
    }
    let at = |t: f64| curve.at(a * t.cos(), b * t.sin());
    if cuts.is_empty() {
        return if inside(r, at(0.0)) {
            vec![(0.0, TAU)]
        } else {
            Vec::new()
        };
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    // Arcs between consecutive crossings, the last one wrapping past 2pi.
    let n = cuts.len();
    let mut arcs: Vec<(f64, f64)> = Vec::with_capacity(n);
    for i in 0..n {
        let t0 = cuts[i];
        let t1 = if i + 1 < n {
            cuts[i + 1]
        } else {
            cuts[0] + TAU
        };
        if t1 > t0 && inside(r, at(0.5 * (t0 + t1))) {
            arcs.push((t0, t1));
        }
    }
    // Join arcs that meet; the wrapping arc may join the first.
    let mut merged: Vec<(f64, f64)> = Vec::with_capacity(arcs.len());
    for arc in arcs {
        match merged.last_mut() {
            Some(last) if last.1 == arc.0 => last.1 = arc.1,
            _ => merged.push(arc),
        }
    }
    if merged.len() >= 2 {
        let last = merged[merged.len() - 1];
        if last.1 == merged[0].0 + TAU {
            merged[0].0 = last.0 - TAU;
            merged.pop();
        }
    }
    merged
}

pub(super) fn line_paths(l: [f64; 3], frame: &Frame) -> Vec<Path> {
    let n = l[0].hypot(l[1]);
    if !(n > 0.0 && n.is_finite() && l[2].is_finite()) {
        return Vec::new();
    }
    let (a, b, k) = (l[0] / n, l[1] / n, l[2] / n);
    let r = frame.visible(RANGE_MARGIN);
    let (cx, cy) = (0.5 * (r.xmin + r.xmax), 0.5 * (r.ymin + r.ymax));
    let reach = (r.xmax - r.xmin).hypot(r.ymax - r.ymin);
    let dist = a * cx + b * cy + k;
    if dist.is_nan() || dist.abs() > reach {
        return Vec::new();
    }
    let (fx, fy) = (cx - a * dist, cy - b * dist);
    let mut cutter = Cutter::new(frame);
    cutter.move_to((fx - reach * b, fy + reach * a));
    cutter.line_to((fx + reach * b, fy - reach * a));
    cutter.finish()
}
