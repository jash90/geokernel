// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Drawable.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawConic.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawConicPart.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPolygon.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The region a fill covers on the canvas: a closed outline in the
//! points of the area, its triangles clipped to the area, and the
//! complement for an inverse fill.

use super::scan;
use crate::interact::ViewTransform;
use eframe::egui::Rect;
use geo_app_core::shape;
use geo_kernel::algo::arc::ArcData;
use geo_kernel::plot::conic::FLATNESS;
use geo_kernel::{ConicData, ConicType};
use std::f64::consts::TAU;

/// A point of the area, from its top left corner.
pub(super) type Point = (f64, f64);
pub(super) type Triangle = [Point; 3];

/// The most points a rim is sampled with.
const RIM_POINTS: usize = 720;
/// How far around the area a rim is followed closely; past it the curve is
/// cut off by the area's bounds.
const NEAR: f64 = 64.0;
/// How far past the area a triangle may reach: the object's stroke covers
/// the cut.
const OVER: f64 = 1.0;

/// The area, in its own points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Bounds {
    pub fn of(rect: Rect) -> Self {
        Self {
            x0: 0.0,
            y0: 0.0,
            x1: f64::from(rect.width()),
            y1: f64::from(rect.height()),
        }
    }

    fn grown(self, by: f64) -> Self {
        Self {
            x0: self.x0 - by,
            y0: self.y0 - by,
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    fn contains(self, p: Point) -> bool {
        p.0 >= self.x0 && p.0 <= self.x1 && p.1 >= self.y0 && p.1 <= self.y1
    }

    /// The distance from the segment `a`-`b` to the bounds, 0 when they meet.
    fn distance(self, a: Point, b: Point) -> f64 {
        // Liang and Barsky: where the segment runs inside.
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for (p, q) in [
            (-dx, a.0 - self.x0),
            (dx, self.x1 - a.0),
            (-dy, a.1 - self.y0),
            (dy, self.y1 - a.1),
        ] {
            if p == 0.0 {
                if q < 0.0 {
                    break;
                }
            } else if p < 0.0 {
                lo = lo.max(q / p);
            } else {
                hi = hi.min(q / p);
            }
        }
        if lo <= hi {
            return 0.0;
        }
        let to_box = |p: Point| {
            (self.x0 - p.0)
                .max(p.0 - self.x1)
                .max(0.0)
                .hypot((self.y0 - p.1).max(p.1 - self.y1).max(0.0))
        };
        let to_segment = |p: Point| {
            let length2 = dx * dx + dy * dy;
            let t = if length2 == 0.0 {
                0.0
            } else {
                (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length2).clamp(0.0, 1.0)
            };
            (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
        };
        to_box(a).min(to_box(b)).min(
            [
                (self.x0, self.y0),
                (self.x1, self.y0),
                (self.x1, self.y1),
                (self.x0, self.y1),
            ]
            .map(to_segment)
            .into_iter()
            .fold(f64::MAX, f64::min),
        )
    }
}

/// The samples of the curve `at(t)` for `t` in `from..to`, from its start
/// to its end (the end left out for a closed curve, where it is the start
/// again); `radius` is its greatest radius on the screen. Where the curve
/// comes near the area its chords stay within [`FLATNESS`] of it; the rest
/// stays coarse, so a curve far larger than the area costs no more than a
/// small one, and never more than [`RIM_POINTS`] points.
pub(super) fn rim(
    at: impl Fn(f64) -> Point,
    (from, to): (f64, f64),
    radius: f64,
    near: Bounds,
    closed: bool,
) -> Vec<Point> {
    if !(to - from).is_finite() || to <= from || !radius.is_finite() {
        return Vec::new();
    }
    let mut points = vec![at(from)];
    let mut left = RIM_POINTS - 1;
    const PIECES: u32 = 8;
    let step = (to - from) / f64::from(PIECES);
    for i in 0..PIECES {
        let a = from + f64::from(i) * step;
        let b = if i == PIECES - 1 { to } else { a + step };
        refine(&mut points, &at, a, b, radius, near, &mut left);
        if (i + 1 < PIECES || !closed) && left > 0 {
            points.push(at(b));
            left -= 1;
        }
    }
    points
}

/// Adds the samples of `at` strictly between `a` and `b`: a piece is halved
/// while its chord may bend more than [`FLATNESS`] near the area.
fn refine(
    points: &mut Vec<Point>,
    at: &dyn Fn(f64) -> Point,
    a: f64,
    b: f64,
    radius: f64,
    near: Bounds,
    left: &mut usize,
) {
    let span = b - a;
    let sag = radius * (1.0 - (span / 2.0).cos());
    if *left == 0 || sag <= FLATNESS || near.distance(at(a), at(b)) > sag + NEAR {
        return;
    }
    let mid = a + span / 2.0;
    refine(points, at, a, mid, radius, near, left);
    if *left == 0 {
        return;
    }
    points.push(at(mid));
    *left -= 1;
    refine(points, at, mid, b, radius, near, left);
}

/// The ellipse through the ends `u` and `v` of its half axes, around
/// `center`: its point at the angle `t`.
pub(super) fn ellipse(center: Point, u: Point, v: Point) -> impl Fn(f64) -> Point {
    move |t| {
        let (sin, cos) = t.sin_cos();
        (
            center.0 + cos * (u.0 - center.0) + sin * (v.0 - center.0),
            center.1 + cos * (u.1 - center.1) + sin * (v.1 - center.1),
        )
    }
}

/// The most points of an outline that is cut into ears, which costs the
/// square of their number at least; a longer one is cut into rows.
const EAR_POINTS: usize = 64;

/// A region a fill covers: its closed outline in the area's points, and
/// the point its triangles fan out from (`None`: the outline is cut into
/// ears, or into rows).
#[derive(Debug, Default)]
pub(super) struct Region {
    pub outline: Vec<Point>,
    pub fan: Option<Point>,
    /// The contours of a path that is cut into rows; the outline is empty.
    rows: Vec<Vec<Point>>,
}

impl Region {
    /// The inside of a circle, or of a conic that is a circle or an
    /// ellipse (`DrawConic`): an ellipse of its half axes.
    pub fn ellipse(d: &ConicData, t: &ViewTransform, area: Bounds) -> Option<Self> {
        if !d.defined || !matches!(d.ty, ConicType::Circle | ConicType::Ellipse) {
            return None;
        }
        let [a, b] = d.half_axes;
        let [[e0x, e0y], [e1x, e1y]] = d.eigenvec;
        let [mx, my] = d.midpoint;
        let center = t.world_to_screen(mx, my);
        let scale = t.xscale().max(t.yscale());
        let outline = rim(
            ellipse(
                center,
                t.world_to_screen(mx + a * e0x, my + a * e0y),
                t.world_to_screen(mx + b * e1x, my + b * e1y),
            ),
            (0.0, TAU),
            a.max(b) * scale,
            area.grown(NEAR),
            true,
        );
        Self::fan(outline, center)
    }

    /// The inside of a circle, an ellipse of its radius on each axis.
    pub fn circle((cx, cy, r): (f64, f64, f64), t: &ViewTransform, area: Bounds) -> Option<Self> {
        if !(r.is_finite() && r > 0.0) {
            return None;
        }
        let center = t.world_to_screen(cx, cy);
        if !(center.0.is_finite() && center.1.is_finite()) {
            return None;
        }
        let (rx, ry) = (r * t.xscale(), r * t.yscale());
        let outline = rim(
            ellipse(center, (center.0 + rx, center.1), (center.0, center.1 + ry)),
            (0.0, TAU),
            rx.max(ry),
            area.grown(NEAR),
            true,
        );
        Self::fan(outline, center)
    }

    /// The inside of an arc or a sector (`DrawConicPart`): an arc closes
    /// on its chord, the segment of its circle; a sector on its centre.
    pub fn part(part: &ArcData, t: &ViewTransform, area: Bounds) -> Option<Self> {
        if !part.defined || !part.is_curved() || !(part.extent.is_finite() && part.extent > 0.0) {
            return None;
        }
        let at = |angle| {
            let (x, y) = geo_app_core::hit::part_at(part, angle);
            t.world_to_screen(x, y)
        };
        let [a, b] = part.conic.half_axes;
        let outline = rim(
            at,
            (part.start, part.start + part.extent),
            a.max(b) * t.xscale().max(t.yscale()),
            area.grown(NEAR),
            false,
        );
        if !part.sector {
            // The midpoint of the chord lies on the closing side. A radius
            // that is no number leaves no rim.
            let (&first, &last) = (outline.first()?, outline.last()?);
            return Self::fan(
                outline,
                ((first.0 + last.0) / 2.0, (first.1 + last.1) / 2.0),
            );
        }
        let [mx, my] = part.conic.midpoint;
        let center = t.world_to_screen(mx, my);
        let mut closed = Vec::with_capacity(outline.len() + 1);
        closed.push(center);
        closed.extend(outline);
        Self::fan(closed, center)
    }

    /// A fan from `center` over the closed `outline`, from the vertex 0
    /// round to it again.
    pub(super) fn fan(outline: Vec<Point>, center: Point) -> Option<Self> {
        let n = outline.len();
        (n >= 3
            && [center.0, center.1, outline[0].0, outline[0].1]
                .iter()
                .all(|v| v.is_finite()))
        .then_some(Self {
            outline,
            fan: Some(center),
            rows: Vec::new(),
        })
    }

    /// The inside of a closed outline that need not be convex.
    pub fn closed(outline: Vec<Point>) -> Option<Self> {
        Self::path(vec![outline])
    }

    /// The inside of a path of closed contours, by the even-odd rule.
    pub fn path(mut contours: Vec<Vec<Point>>) -> Option<Self> {
        contours.retain(|contour| contour.len() >= 3);
        match contours.as_slice() {
            [] => None,
            [one] if one.len() <= EAR_POINTS && !scan::crosses_itself(one) => Some(Self {
                outline: contours.pop()?,
                fan: None,
                rows: Vec::new(),
            }),
            _ => Some(Self {
                rows: contours,
                ..Self::default()
            }),
        }
    }

    /// The triangles that cover the region inside the area grown by
    /// [`OVER`].
    pub fn covering(&self, area: Bounds) -> Vec<Triangle> {
        let bounds = area.grown(OVER);
        if !self.rows.is_empty() {
            return scan::fill(&self.rows, bounds, false);
        }
        let mut out = Vec::new();
        let mut add = |triangle: Triangle| {
            let twice = (triangle[1].0 - triangle[0].0) * (triangle[2].1 - triangle[0].1)
                - (triangle[1].1 - triangle[0].1) * (triangle[2].0 - triangle[0].0);
            if twice == 0.0 || !twice.is_finite() {
                return;
            }
            if triangle.iter().all(|&p| bounds.contains(p)) {
                out.push(triangle);
            } else {
                for p in clip(triangle, bounds) {
                    let twice = (p[1].0 - p[0].0) * (p[2].1 - p[0].1)
                        - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
                    if twice != 0.0 {
                        out.push(p);
                    }
                }
            }
        };
        match self.fan {
            Some(center) => {
                let n = self.outline.len();
                for i in 0..n {
                    add([center, self.outline[i], self.outline[(i + 1) % n]]);
                }
            }
            None => {
                for [a, b, c] in shape::triangulate(&self.outline) {
                    add([self.outline[a], self.outline[b], self.outline[c]]);
                }
            }
        }
        out
    }

    /// The triangles that cover the area outside the region: an inverse
    /// fill (`createInverseShape`: the view minus the region).
    pub fn outside(&self, area: Bounds) -> Vec<Triangle> {
        if !self.rows.is_empty() {
            return scan::fill(&self.rows, area, true);
        }
        complement(&self.outline, area)
    }
}

/// A convex polygon clipped to a rectangle (Sutherland and Hodgman): one
/// side at a time.
pub(super) fn clip_convex(polygon: &[Point], b: Bounds) -> Vec<Point> {
    let mut polygon = polygon.to_vec();
    for side in 0..4 {
        if polygon.is_empty() {
            break;
        }
        let inside = |p: Point| match side {
            0 => p.0 >= b.x0,
            1 => p.0 <= b.x1,
            2 => p.1 >= b.y0,
            _ => p.1 <= b.y1,
        };
        let crossing = |p: Point, q: Point| match side {
            0 => (b.x0, p.1 + (q.1 - p.1) * (b.x0 - p.0) / (q.0 - p.0)),
            1 => (b.x1, p.1 + (q.1 - p.1) * (b.x1 - p.0) / (q.0 - p.0)),
            2 => (p.0 + (q.0 - p.0) * (b.y0 - p.1) / (q.1 - p.1), b.y0),
            _ => (p.0 + (q.0 - p.0) * (b.y1 - p.1) / (q.1 - p.1), b.y1),
        };
        polygon = clip_edge(&polygon, inside, crossing);
    }
    polygon
}

/// The polygon cut at one side: the points inside, and where the edges
/// cross the side.
fn clip_edge(
    polygon: &[Point],
    inside: impl Fn(Point) -> bool,
    crossing: impl Fn(Point, Point) -> Point,
) -> Vec<Point> {
    let mut out = Vec::with_capacity(polygon.len() + 1);
    let mut previous = polygon[polygon.len() - 1];
    let mut previous_inside = inside(previous);
    for &current in polygon {
        let current_inside = inside(current);
        if current_inside != previous_inside {
            out.push(crossing(previous, current));
        }
        if current_inside {
            out.push(current);
        }
        (previous, previous_inside) = (current, current_inside);
    }
    out
}

/// A triangle clipped to the bounds: what is left, in triangles.
fn clip([a, b, c]: Triangle, bounds: Bounds) -> Vec<Triangle> {
    match clip_convex(&[a, b, c], bounds).as_slice() {
        [p, rest @ ..] => rest.windows(2).map(|pair| [*p, pair[0], pair[1]]).collect(),
        _ => Vec::new(),
    }
}

const TINY: f64 = 1e-9;

/// The area outside the closed `outline` (`createInverseShape`), in
/// strips between the rows of its vertices: in each strip the outline's
/// edges are straight, and the outside runs from the area's left side to
/// the first edge, between the pairs of edges that follow, and from the
/// last edge to the right side.
fn complement(outline: &[Point], area: Bounds) -> Vec<Triangle> {
    let outline = clip_convex(outline, area);
    let mut out = Vec::new();
    let whole = [
        (area.x0, area.y0),
        (area.x1, area.y0),
        (area.x1, area.y1),
        (area.x0, area.y1),
    ];
    if outline.len() < 3 {
        out.push([whole[0], whole[1], whole[2]]);
        out.push([whole[0], whole[2], whole[3]]);
        return out;
    }
    let top = outline.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let bottom = outline
        .iter()
        .map(|p| p.1)
        .fold(f64::NEG_INFINITY, f64::max);
    // Above and below the outline: the whole width.
    for (y0, y1) in [(area.y0, top), (bottom, area.y1)] {
        if y1 - y0 > TINY {
            out.push([(area.x0, y0), (area.x1, y0), (area.x1, y1)]);
            out.push([(area.x0, y0), (area.x1, y1), (area.x0, y1)]);
        }
    }
    // The rows of the vertices between them.
    let mut rows: Vec<f64> = outline
        .iter()
        .map(|p| p.1)
        .filter(|y| (*y - top).abs() > TINY && (*y - bottom).abs() > TINY)
        .collect();
    rows.sort_by(f64::total_cmp);
    rows.dedup_by(|a, b| (*b - *a).abs() < TINY);
    let n = outline.len();
    let edges_at = std::iter::once(top)
        .chain(rows)
        .chain(std::iter::once(bottom));
    let strips = edges_at.clone().zip(edges_at.skip(1)).collect::<Vec<_>>();
    for (y0, y1) in strips {
        if y1 - y0 <= TINY {
            continue;
        }
        // Where the outline's edges cross the strip: at its bottom and top.
        let mut edges: Vec<(f64, f64)> = (0..n)
            .filter_map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                // A vertex lies on the row it names up to rounding.
                let (low, high) = (a.1.min(b.1), a.1.max(b.1));
                if high - low <= TINY || low > y0 + TINY || high < y1 - TINY {
                    return None;
                }
                let x = |y: f64| a.0 + (b.0 - a.0) * ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0);
                Some((x(y0), x(y1)))
            })
            .collect();
        edges.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
        for k in (0..=edges.len()).step_by(2) {
            let (lb, lt) = if k == 0 {
                (area.x0, area.x0)
            } else {
                edges[k - 1]
            };
            let (rb, rt) = edges.get(k).map_or((area.x1, area.x1), |&e| e);
            trapezoid((lb, y0), (rb, y0), (rt, y1), (lt, y1), &mut out);
        }
    }
    out
}

/// A strip of the area between `bottom` and `top`: `left` and `right` are
/// where its sides are at each height.
fn trapezoid(a: Point, b: Point, c: Point, d: Point, out: &mut Vec<Triangle>) {
    let twice =
        |a: Point, b: Point, c: Point| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    // a, b: along the bottom; d, c: along the top.
    if twice(a, b, c).abs() > TINY {
        out.push([a, b, c]);
    }
    if twice(a, c, d).abs() > TINY {
        out.push([a, c, d]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;

    const AREA: Bounds = Bounds {
        x0: 0.0,
        y0: 0.0,
        x1: 200.0,
        y1: 100.0,
    };

    fn area_of(triangles: &[Triangle]) -> f64 {
        triangles
            .iter()
            .map(|[a, b, c]| ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)) / 2.0)
            .sum::<f64>()
            .abs()
    }

    fn disc(center: Point, r: f64) -> Region {
        let outline = rim(
            ellipse(center, (center.0 + r, center.1), (center.0, center.1 + r)),
            (0.0, TAU),
            r,
            AREA.grown(NEAR),
            true,
        );
        Region::fan(outline, center).unwrap()
    }

    /// Whether two outlines are the same cycle of points.
    fn same_cycle(a: &[Point], b: &[Point]) -> bool {
        a.len() == b.len()
            && (0..a.len()).any(|start| (0..a.len()).all(|i| a[(start + i) % a.len()] == b[i]))
    }

    /// The area less the margin a covering may reach into.
    fn inner() -> Bounds {
        Bounds {
            x0: AREA.x0 + OVER,
            y0: AREA.y0 + OVER,
            x1: AREA.x1 - OVER,
            y1: AREA.y1 - OVER,
        }
    }

    #[test]
    fn a_disc_is_covered_up_to_the_flatness_of_its_rim() {
        for r in [10.0, 50.0] {
            let disc = disc((100.0, 50.0), r);
            let want = std::f64::consts::PI * r * r;
            let got = area_of(&disc.covering(AREA));
            // The chords cut off less than a ring of the flatness.
            assert!(
                (0.0..=TAU * r * FLATNESS).contains(&(want - got)),
                "{r}: {got} against {want} with {} points",
                disc.outline.len()
            );
            assert!(disc.outline.len() <= RIM_POINTS);
            assert!(disc.outline.len() >= 16, "{}", disc.outline.len());
            // A closed rim does not repeat its start.
            assert_ne!(disc.outline[0], disc.outline[disc.outline.len() - 1]);
        }
        // A disc wider than the area: what lies inside it, two circular
        // segments of the disc less.
        let (r, d) = (90.0, 51.0);
        let got = area_of(&disc((100.0, 50.0), r).covering(AREA));
        let want = 2.0 * (d * (r * r - d * d).sqrt() + r * r * (d / r).asin());
        assert!(
            (got - want).abs() < TAU * r * FLATNESS,
            "{got} against {want}"
        );
    }

    /// A disc far larger than the area, its centre out of the area: the
    /// part of the rim near the area is followed within the flatness and
    /// the rest costs nothing.
    #[test]
    fn a_huge_disc_stays_small_and_exact() {
        // The rim crosses the middle of the area, flat to a thousandth of
        // a point: the disc covers its lower half.
        let (cx, cy, r) = (100.0, 50.0 - 5_000_000.0, 5_000_000.0_f64);
        let far = disc((cx, cy), r);
        assert!(far.outline.len() <= RIM_POINTS, "{}", far.outline.len());
        let triangles = far.covering(AREA);
        let covered = area_of(&triangles);
        // Up to the margin the stroke covers.
        assert!((10_250.0..10_310.0).contains(&covered), "{covered}");
        for triangle in &triangles {
            for p in triangle {
                assert!(AREA.grown(OVER).contains(*p), "{p:?}");
            }
        }
        // A disc around the area covers it whole.
        let whole = disc((100.0, 50.0), 5_000_000.0).covering(AREA);
        let covered = area_of(&whole);
        let bounds = AREA.grown(OVER);
        let want = (bounds.x1 - bounds.x0) * (bounds.y1 - bounds.y0);
        assert!((covered - want).abs() < 1.0, "{covered} against {want}");
    }

    #[test]
    fn the_complement_covers_what_the_region_leaves() {
        let total = 200.0 * 100.0;
        for (center, r) in [
            ((100.0, 50.0), 10.0),
            ((100.0, 50.0), 75.0),
            ((100.0, 50.0), 300.0),
            ((-40.0, 10.0), 60.0),
            ((260.0, 120.0), 150.0),
            ((100.0, 50.0), 5_000_000.0),
        ] {
            let region = disc(center, r);
            // Inside and outside share the same chords, and a covering of
            // the inner area reaches just to the area: together it.
            let inside = area_of(&region.covering(inner()));
            let outside = area_of(&region.outside(AREA));
            assert!(
                (inside + outside - total).abs() < 1e-6 * total,
                "{center:?} {r}: {inside} + {outside} against {total}"
            );
        }
        // A region made of straight sides fits exactly.
        let square = Region::closed(vec![
            (50.0, 25.0),
            (150.0, 25.0),
            (150.0, 75.0),
            (50.0, 75.0),
        ])
        .unwrap();
        assert!((area_of(&square.outside(AREA)) - 15_000.0).abs() < 1e-6);
        assert!((area_of(&square.covering(inner())) - 5_000.0).abs() < 1e-6);
        // A concave outline, a U of area 8000: the notch is outside it.
        let notch = Region::closed(vec![
            (20.0, 20.0),
            (180.0, 20.0),
            (180.0, 80.0),
            (120.0, 80.0),
            (120.0, 40.0),
            (80.0, 40.0),
            (80.0, 80.0),
            (20.0, 80.0),
        ])
        .unwrap();
        assert!((area_of(&notch.covering(inner())) - 8_000.0).abs() < 1e-6);
        assert!((area_of(&notch.outside(AREA)) - 12_000.0).abs() < 1e-6);
    }

    #[test]
    fn an_outline_is_clipped_to_the_bounds() {
        let b = Bounds {
            x0: 0.0,
            y0: 0.0,
            x1: 40.0,
            y1: 40.0,
        };
        assert!(same_cycle(
            &clip_convex(&[(10.0, 10.0), (60.0, 10.0), (60.0, 60.0), (10.0, 60.0)], b),
            &[(10.0, 10.0), (40.0, 10.0), (40.0, 40.0), (10.0, 40.0)]
        ));
        // Two vertices out: an edge crosses two sides, another one.
        assert!(same_cycle(
            &clip_convex(&[(-10.0, 10.0), (50.0, 10.0), (20.0, 70.0)], b),
            &[
                (5.0, 40.0),
                (0.0, 30.0),
                (0.0, 10.0),
                (40.0, 10.0),
                (40.0, 30.0),
                (35.0, 40.0)
            ]
        ));
        assert!(clip_convex(&[(50.0, 50.0), (60.0, 50.0), (55.0, 60.0)], b).is_empty());
    }

    #[test]
    fn a_sector_is_a_pie_and_an_arc_its_segment() {
        use crate::view::Camera;
        let c = geo_kernel::script::load(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 4)\narc = CircularArc(A, B, C)\nsector = CircularSector(A, B, C)\n",
        )
        .unwrap();
        let (w, h) = (1400.0_f32, 900.0_f32);
        let t = Camera::STANDARD.transform(f64::from(w), f64::from(h));
        let area = Bounds::of(Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(w, h)));
        // A quarter of a circle of radius 4.
        let r = 4.0 * t.xscale();
        let quarter = std::f64::consts::FRAC_PI_4 * r * r;
        let slack = std::f64::consts::PI * r * FLATNESS;
        let arc = c.arc(c.id("arc").unwrap()).unwrap();
        let segment = Region::part(&arc, &t, area).unwrap();
        // The rim runs from B to C.
        let (b, cc) = (t.world_to_screen(4.0, 0.0), t.world_to_screen(0.0, 4.0));
        assert_eq!(segment.outline[0], b);
        assert_eq!(segment.outline[segment.outline.len() - 1], cc);
        // The segment is the quarter disc less the half square.
        let got = area_of(&segment.covering(area));
        assert!((got - (quarter - r * r / 2.0)).abs() < slack, "{got}");
        let sector = c.arc(c.id("sector").unwrap()).unwrap();
        let pie = Region::part(&sector, &t, area).unwrap();
        let got = area_of(&pie.covering(area));
        assert!((got - quarter).abs() < slack, "{got}");
        assert_eq!(pie.outline.len(), segment.outline.len() + 1);
    }

    /// An arc of a radius that is no number has no inside.
    #[test]
    fn an_arc_without_a_finite_radius_covers_nothing() {
        use crate::view::Camera;
        let c = geo_kernel::script::load(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 4)\narc = CircularArc(A, B, C)\n",
        )
        .unwrap();
        let t = Camera::STANDARD.transform(200.0, 100.0);
        for radius in [f64::INFINITY, f64::NAN] {
            let mut arc = c.arc(c.id("arc").unwrap()).unwrap();
            arc.conic.half_axes = [radius; 2];
            assert!(Region::part(&arc, &t, AREA).is_none());
            arc.sector = true;
            assert!(Region::part(&arc, &t, AREA).is_none());
        }
    }
}
