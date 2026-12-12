// Recognition decisions and stroke moments follow EuclidianPenFreehand.java,
// GeoGebra revision 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! Screen-space stroke recognition and construction recipes.

use crate::interact::ViewTransform;
use crate::labels::{next_label, polygon_label};
use geo_kernel::{ConicData, ConicType, Construction, Kind};
use std::fmt::Write as _;

pub const MAX_STROKE_SAMPLES: usize = 512;
const MAX_FUNCTION_COLUMNS: usize = 2048;
type Point = (f64, f64);

enum Shape {
    Segment([Point; 2]),
    Polygon(Vec<Point>),
    Circle(Point, f64),
    Ellipse([Point; 3]),
    Hyperbola([Point; 3]),
}

fn distance(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The stroke moments of the points `start..=end` (`Inertia`): sums
/// weighted by the length of each step, from its first point.
#[derive(Clone, Copy, Default)]
struct Inertia {
    mass: f64,
    sx: f64,
    sxx: f64,
    sy: f64,
    sxy: f64,
    syy: f64,
}

impl Inertia {
    /// `calc_inertia`
    fn of(points: &[Point], start: usize, end: usize) -> Self {
        let mut s = Self::default();
        for i in start..end {
            s.add(points, i, 1.0);
        }
        s
    }

    /// `incrInertia`: adds (or with `coeff` −1 removes) the step from
    /// point `start`.
    fn add(&mut self, points: &[Point], start: usize, coeff: f64) {
        let (Some(&(x1, y1)), Some(&(x2, y2))) = (points.get(start), points.get(start + 1)) else {
            return;
        };
        let dm = coeff * (x2 - x1).hypot(y2 - y1);
        self.mass += dm;
        self.sx += dm * x1;
        self.sy += dm * y1;
        self.sxx += dm * x1 * x1;
        self.syy += dm * y1 * y1;
        self.sxy += dm * x1 * y1;
    }

    fn xx(&self) -> f64 {
        if self.mass <= 0.0 {
            return 0.0;
        }
        (self.sxx - self.sx * self.sx / self.mass) / self.mass
    }

    fn xy(&self) -> f64 {
        if self.mass <= 0.0 {
            return 0.0;
        }
        (self.sxy - self.sx * self.sy / self.mass) / self.mass
    }

    fn yy(&self) -> f64 {
        if self.mass <= 0.0 {
            return 0.0;
        }
        (self.syy - self.sy * self.sy / self.mass) / self.mass
    }

    /// `i_det`: 0 for a straight piece, 1 for a round one.
    fn det(&self) -> f64 {
        let (ixx, iyy, ixy) = (self.xx(), self.yy(), self.xy());
        if self.mass <= 0.0 || ixx + iyy <= 0.0 {
            return 0.0;
        }
        4.0 * (ixx * iyy - ixy * ixy) / (ixx + iyy) / (ixx + iyy)
    }

    fn center(&self) -> Point {
        (self.sx / self.mass, self.sy / self.mass)
    }
}

/// `getCost`
fn cost(a: &Inertia, b: &Inertia) -> f64 {
    a.det() * a.det() + b.det() * b.det()
}

/// `LINE_MAX_DET`
const LINE_MAX_DET: f64 = 0.015;
/// `MAX_POLYGON_SIDES`
const MAX_POLYGON_SIDES: usize = 4;
/// `SLANT_TOLERANCE`
const SLANT_TOLERANCE: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// `RECTANGLE_LINEAR_TOLERANCE` and `POLYGON_LINEAR_TOLERANCE` of the
/// Freehand Shape tool.
const LINEAR_TOLERANCE: f64 = 0.20;
/// `RECTANGLE_ANGLE_TOLERANCE`
const RECTANGLE_ANGLE_TOLERANCE: f64 = 15.0 * std::f64::consts::PI / 180.0;

/// A straight piece of a stroke in screen coordinates (`RecoSegment`).
#[derive(Clone, Copy, Debug, Default)]
struct Edge {
    start: usize,
    center: Point,
    angle: f64,
    radius: f64,
    from: Point,
    to: Point,
    reversed: bool,
}

impl Edge {
    /// `getSegmentGeometry`
    fn of(points: &[Point], s: &Inertia, start: usize, end: usize) -> Self {
        let center = s.center();
        let (a, b, c) = (s.xx(), s.xy(), s.yy());
        let angle = (2.0 * b).atan2(a - c) / 2.0;
        let (sin, cos) = angle.sin_cos();
        let (mut min, mut max) = (0.0_f64, 0.0_f64);
        for &(x, y) in points.get(start..=end).unwrap_or_default() {
            let along = (x - center.0) * cos + (y - center.1) * sin;
            min = min.min(along);
            max = max.max(along);
        }
        Self {
            start,
            center,
            angle,
            radius: (3.0 * (a + c)).sqrt(),
            from: (center.0 + min * cos, center.1 + min * sin),
            to: (center.0 + max * cos, center.1 + max * sin),
            reversed: false,
        }
    }

    /// The end that meets the next edge, or with `next` false the one that
    /// meets the previous edge.
    fn joint(&self, next: bool) -> Point {
        if self.reversed == next {
            self.from
        } else {
            self.to
        }
    }
}

/// `calc_edge_isect`
fn meet(a: &Edge, b: &Edge) -> Point {
    let t = (b.center.0 - a.center.0) * b.angle.sin() - (b.center.1 - a.center.1) * b.angle.cos();
    let t = t / (b.angle - a.angle).sin();
    (
        a.center.0 + t * a.angle.cos(),
        a.center.1 + t * a.angle.sin(),
    )
}

/// The straight pieces of earlier strokes that a later stroke can close
/// into a polygon (`recos`, `recognizerQueueLength`). The pen of the
/// Freehand Shape tool keeps them until a polygon is made.
#[derive(Clone, Debug, Default)]
pub struct Edges {
    edges: [Edge; MAX_POLYGON_SIDES + 1],
    len: usize,
}

/// The pieces of one stroke (`getPolygonal`, `findPolygonal`, ported from
/// xournal): up to [`MAX_POLYGON_SIDES`] straight pieces, split at `brk`.
struct Polygonal<'a> {
    points: &'a [Point],
    brk: [usize; MAX_POLYGON_SIDES + 1],
    inertias: [Inertia; MAX_POLYGON_SIDES],
}

impl<'a> Polygonal<'a> {
    fn of(points: &'a [Point]) -> (Self, usize) {
        let mut p = Self {
            points,
            brk: [0; MAX_POLYGON_SIDES + 1],
            inertias: [Inertia::default(); MAX_POLYGON_SIDES],
        };
        let n = p.find(0, points.len() - 1, MAX_POLYGON_SIDES, 0, 0);
        (p, n)
    }

    fn find(
        &mut self,
        start: usize,
        end: usize,
        n: usize,
        offset1: usize,
        offset2: usize,
    ) -> usize {
        if end == start || n == 0 {
            return 0;
        }
        let nsides = if end - start < 5 { 1 } else { n };
        let points = self.points;
        // a linear piece that is big enough
        let found = (0..nsides).find_map(|k| {
            let i1 = start + k * (end - start) / nsides;
            let i2 = start + (k + 1) * (end - start) / nsides;
            let s = Inertia::of(points, i1, i2);
            (s.det() < LINE_MAX_DET).then_some((i1, i2, s))
        });
        let Some((mut i1, mut i2, mut s)) = found else {
            return 0;
        };
        loop {
            let (mut s1, mut s2) = (s, s);
            let det1 = if i1 > start {
                s1.add(points, i1 - 1, 1.0);
                s1.det()
            } else {
                1.0
            };
            let det2 = if i2 < end {
                s2.add(points, i2, 1.0);
                s2.det()
            } else {
                1.0
            };
            if det1 < det2 && det1 < LINE_MAX_DET {
                i1 -= 1;
                s = s1;
            } else if det2 < det1 && det2 < LINE_MAX_DET {
                i2 += 1;
                s = s2;
            } else {
                break;
            }
        }
        let n1 = if i1 > start {
            let rest = if i2 == end {
                nsides - 1
            } else {
                nsides.saturating_sub(2)
            };
            let n1 = self.find(start, i1, rest, offset1, offset2);
            if n1 == 0 {
                return 0;
            }
            n1
        } else {
            0
        };
        let (Some(_), Some(_), Some(_)) = (
            self.brk.get(n1 + offset1),
            self.brk.get(n1 + 1 + offset1),
            self.inertias.get(offset2 + n1),
        ) else {
            return 0;
        };
        self.brk[n1 + offset1] = i1;
        self.brk[n1 + 1 + offset1] = i2;
        self.inertias[offset2 + n1] = s;
        let n2 = if i2 < end {
            let Some(rest) = nsides.checked_sub(n1 + 1) else {
                return 0;
            };
            let n2 = self.find(i2, end, rest, offset1 + n1 + 1, offset2 + n1 + 1);
            if n2 == 0 {
                return 0;
            }
            n2
        } else {
            0
        };
        n1 + n2 + 1
    }

    /// `optimizePolygonal`: moves each break while that straightens the
    /// pieces on both sides.
    fn optimize(&mut self, nsides: usize) {
        let points = self.points;
        for i in 1..nsides {
            let (mut t1, mut t2) = (self.inertias[i - 1], self.inertias[i]);
            let mut cost0 = cost(&t1, &t2);
            let mut improved = false;
            while self.brk[i] > self.brk[i - 1] + 1 {
                t1.add(points, self.brk[i] - 1, -1.0);
                t2.add(points, self.brk[i] - 1, 1.0);
                let next = cost(&t1, &t2);
                if next >= cost0 {
                    break;
                }
                improved = true;
                cost0 = next;
                self.brk[i] -= 1;
                (self.inertias[i - 1], self.inertias[i]) = (t1, t2);
            }
            if improved {
                continue;
            }
            (t1, t2) = (self.inertias[i - 1], self.inertias[i]);
            while self.brk[i] + 1 < self.brk[i + 1] {
                t1.add(points, self.brk[i], 1.0);
                t2.add(points, self.brk[i], -1.0);
                let next = cost(&t1, &t2);
                if next >= cost0 {
                    break;
                }
                cost0 = next;
                self.brk[i] += 1;
                (self.inertias[i - 1], self.inertias[i]) = (t1, t2);
            }
        }
    }
}

impl Edges {
    /// `tryLine`: the stroke of one piece is a segment, snapped to the
    /// axes within [`SLANT_TOLERANCE`]. Like the reference, it writes the
    /// first slot of the queue.
    fn line(&mut self, p: &Polygonal) -> [Point; 2] {
        let mut e = Edge::of(p.points, &p.inertias[0], p.brk[0], p.brk[1]);
        if e.angle.abs() < SLANT_TOLERANCE {
            e.angle = 0.0;
            e.from.1 = e.center.1;
            e.to.1 = e.center.1;
        }
        if e.angle.abs() > std::f64::consts::FRAC_PI_2 - SLANT_TOLERANCE {
            e.angle = std::f64::consts::FRAC_PI_2.copysign(e.angle);
            e.from.0 = e.center.0;
            e.to.0 = e.center.0;
        }
        self.edges[0] = e;
        [e.from, e.to]
    }

    /// `tryPolygon`: queues the `n` pieces of the stroke, dropping the
    /// oldest strokes beyond [`MAX_POLYGON_SIDES`] pieces, and closes the
    /// last four or three pieces into a rectangle, triangle or
    /// quadrilateral; a polygon empties the queue.
    fn polygon(&mut self, mut p: Polygonal, n: usize) -> Option<Vec<Point>> {
        p.optimize(n);
        while n + self.len > MAX_POLYGON_SIDES {
            let mut j = 1;
            while j < self.len && self.edges[j].start != 0 {
                j += 1;
            }
            self.len -= j;
            for k in 0..self.len {
                let next = self.edges[k + j];
                // the reference copies `y2` into `y1` here
                self.edges[k] = Edge {
                    from: (next.from.0, next.to.1),
                    ..next
                };
            }
        }
        for j in 0..n {
            self.edges[self.len + j] = Edge::of(p.points, &p.inertias[j], p.brk[j], p.brk[j + 1]);
        }
        self.len += n;
        let made = self
            .rectangle()
            .or_else(|| self.closed(3))
            .or_else(|| self.closed(4));
        if made.is_some() {
            self.len = 0;
        }
        made
    }

    /// The last `n` queued pieces, when they start a stroke.
    fn last(&mut self, n: usize) -> Option<&mut [Edge]> {
        let first = self.len.checked_sub(n)?;
        let edges = &mut self.edges[first..self.len];
        (edges[0].start == 0).then_some(edges)
    }

    /// The corners where each piece meets the next, the first being where
    /// the last piece meets the first.
    fn corners(edges: &[Edge]) -> Vec<Point> {
        let n = edges.len();
        let mut corners: Vec<_> = (0..n)
            .map(|i| meet(&edges[i], &edges[(i + 1) % n]))
            .collect();
        corners.rotate_right(1);
        corners
    }

    /// `try_rectangle`
    fn rectangle(&mut self) -> Option<Vec<Point>> {
        let edges = self.last(4)?;
        let mut average = 0.0;
        for i in 0..4 {
            let (r1, r2) = (edges[i], edges[(i + 1) % 4]);
            if ((r1.angle - r2.angle).abs() - std::f64::consts::FRAC_PI_2).abs()
                > RECTANGLE_ANGLE_TOLERANCE
            {
                return None;
            }
            average += r1.angle;
            let turn = (i + 1) as f64 * std::f64::consts::FRAC_PI_2;
            average += if r2.angle > r1.angle { turn } else { -turn };
            edges[i].reversed = (r1.to.0 - r1.from.0) * (r2.center.0 - r1.center.0)
                + (r1.to.1 - r1.from.1) * (r2.center.1 - r1.center.1)
                < 0.0;
        }
        for i in 0..4 {
            let (r1, r2) = (edges[i], edges[(i + 1) % 4]);
            if distance(r1.joint(true), r2.joint(false))
                > LINEAR_TOLERANCE * (r1.radius + r2.radius)
            {
                return None;
            }
        }
        average /= 4.0;
        if average.abs() < SLANT_TOLERANCE {
            average = 0.0;
        }
        if average.abs() > std::f64::consts::FRAC_PI_2 - SLANT_TOLERANCE {
            average = std::f64::consts::FRAC_PI_2;
        }
        for (i, edge) in edges.iter_mut().enumerate() {
            edge.angle = average + i as f64 * std::f64::consts::FRAC_PI_2;
        }
        Some(Self::corners(edges))
    }

    /// `try_closed_polygon`
    fn closed(&mut self, n: usize) -> Option<Vec<Point>> {
        let edges = self.last(n)?;
        for i in 0..n {
            let (r1, r2) = (edges[i], edges[(i + 1) % n]);
            let pt = meet(&r1, &r2);
            edges[i].reversed = distance(pt, r1.from) < distance(pt, r1.to);
        }
        for i in 0..n {
            let (r1, r2) = (edges[i], edges[(i + 1) % n]);
            let pt = meet(&r1, &r2);
            if distance(r1.joint(true), pt) + distance(r2.joint(false), pt)
                > LINEAR_TOLERANCE * (r1.radius + r2.radius)
            {
                return None;
            }
        }
        Some(Self::corners(edges))
    }
}

/// `makeAConic`: the right singular vector of the smallest singular value
/// of the ten sampled rows `[1, y, x, y², xy, x²]` (commons-math
/// `SingularValueDecomposition`, column 5 of `V`) gives the conic, which is
/// kept when both half axes are more than [`CONIC_AXIS_ERROR_RATIO`] times
/// the mean distance of the stroke from it. The shape is made of the foci
/// (`AlgoFocus`, in the order the sign of the singular vector gives) and
/// the point the origin moves to on the conic (`AlgoDispatcher.point`).
fn conic(stroke: &[Point]) -> Option<Shape> {
    const SAMPLES: usize = 10;
    /// Work allowed to the decomposition of the 10 × 6 matrix.
    const SVD_WORK: u64 = 1 << 20;
    if stroke.len() < SAMPLES {
        return None;
    }
    let step = stroke.len() / SAMPLES;
    let rows: Vec<Vec<f64>> = stroke
        .iter()
        .step_by(step)
        .take(SAMPLES)
        .map(|&(x, y)| vec![1.0, y, x, y * y, x * y, x * x])
        .collect();
    let spent = std::cell::Cell::new(0u64);
    let (_, _, v) = geo_kernel::expr::singular_value_decomposition(rows, |work| {
        spent.set(spent.get().saturating_add(work));
        spent.get() <= SVD_WORK
    })?;
    // `coeffs[5 - i] = V(i, 5)`: x², xy, y², x, y, 1
    let c: Vec<f64> = (0..6).map(|i| v[5 - i][5]).collect();
    if !c.iter().all(|x| x.is_finite()) {
        return None;
    }
    // `GeoConic(cons, coeffs)`: the matrix A, C, F, B/2, D/2, E/2
    let mut fitted = ConicData::new();
    fitted.set_matrix([c[0], c[2], c[5], c[1] / 2.0, c[3] / 2.0, c[4] / 2.0]);
    let hyperbola = match fitted.ty {
        ConicType::Ellipse | ConicType::Circle => false,
        ConicType::Hyperbola => true,
        _ => return None,
    };
    let mut error = 0.0;
    for &p in stroke {
        error += distance(p, fitted.closest_point(p)?);
    }
    error /= stroke.len() as f64;
    let [a, b] = fitted.half_axes;
    if !(fitted.defined && a / error > CONIC_AXIS_ERROR_RATIO && b / error > CONIC_AXIS_ERROR_RATIO)
    {
        return None;
    }
    let [cx, cy] = fitted.midpoint;
    let [ux, uy] = fitted.eigenvec[0];
    let e = fitted.linear_eccentricity;
    let (dx, dy) = (e * ux, e * uy);
    let points = [
        (cx - dx, cy - dy),
        (cx + dx, cy + dy),
        fitted.closest_point((0.0, 0.0))?,
    ];
    if !points.iter().all(|&(x, y)| x.is_finite() && y.is_finite()) {
        return None;
    }
    Some(if hyperbola {
        Shape::Hyperbola(points)
    } else {
        Shape::Ellipse(points)
    })
}

/// `EuclidianPenFreehand.CONIC_AXIS_ERROR_RATIO`
const CONIC_AXIS_ERROR_RATIO: f64 = 10.0;

/// `checkShapes`: a segment or polygon (`tryPolygonOrLine`), a circle
/// (`tryCircle`), then a conic (`makeAConic`).
fn shape(stroke: &[Point], view: &ViewTransform, edges: &mut Edges) -> Option<Shape> {
    let world = |(x, y)| view.screen_to_world(x, y);
    let (pieces, n) = Polygonal::of(stroke);
    if n == 1 {
        return Some(Shape::Segment(edges.line(&pieces).map(world)));
    }
    if n > 1 {
        if let Some(corners) = edges.polygon(pieces, n) {
            return Some(Shape::Polygon(corners.into_iter().map(world).collect()));
        }
    }
    let s = Inertia::of(stroke, 0, stroke.len() - 1);
    if s.det() > 0.95 {
        // `scoreCircle`
        let center = s.center();
        let radius = if s.xx() + s.yy() <= 0.0 {
            0.0
        } else {
            (s.xx() + s.yy()).sqrt()
        };
        let score = stroke
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]) * (distance(pair[0], center) - radius).abs())
            .sum::<f64>()
            / (s.mass * radius);
        if score < 0.10 {
            let r = (s.xx() / view.xscale().powi(2) + s.yy() / view.yscale().powi(2)).sqrt();
            return Some(Shape::Circle(world(center), r));
        }
    }
    let world_stroke: Vec<_> = stroke.iter().copied().map(world).collect();
    conic(&world_stroke)
}

/// First y in each integer pixel column wins. Missing columns are interpolated
/// in screen order after the reference's 90 percent monotonicity test.
fn function_data(stroke: &[Point], view: &ViewTransform) -> Option<Vec<f64>> {
    let forward = stroke
        .windows(2)
        .filter(|pair| pair[0].0 <= pair[1].0)
        .count() as f64
        / (stroke.len() - 1) as f64;
    if (0.1..=0.9).contains(&forward) {
        return None;
    }
    let xs = stroke.iter().map(|p| p.0 as i64);
    let min = xs.clone().min()?;
    let max = xs.max()?;
    let width = usize::try_from(max.checked_sub(min)?).ok()?;
    if width >= MAX_FUNCTION_COLUMNS {
        return None;
    }
    let world_x = |x| crate::snap::check_decimal_fraction(view.screen_to_world(x, 0.0).0);
    let mut samples = vec![None; width + 1];
    for &(x, y) in stroke {
        samples[(x as i64 - min) as usize].get_or_insert(view.screen_to_world(x, y).1);
    }
    let mut result = vec![world_x(min as f64), world_x(max as f64)];
    let mut next = samples
        .iter()
        .enumerate()
        .filter_map(|(i, y)| y.map(|y| (i, y)));
    let mut previous = next.next()?;
    result.push(crate::snap::check_decimal_fraction(previous.1));
    for (i, y) in next {
        let (j, before) = previous;
        for k in j + 1..=i {
            let value = (before * (i - k) as f64 + y * (k - j) as f64) / (i - j) as f64;
            result.push(crate::snap::check_decimal_fraction(value));
        }
        previous = (i, y);
    }
    Some(result)
}

pub(crate) fn recognize(
    c: &Construction,
    world: &[Point],
    view: &ViewTransform,
    function_only: bool,
    edges: &mut Edges,
) -> Option<(Vec<String>, Vec<String>)> {
    if !(2..=MAX_STROKE_SAMPLES).contains(&world.len()) {
        return None;
    }
    let stroke: Vec<_> = world
        .iter()
        .map(|&(x, y)| {
            let (x, y) = view.world_to_screen(x, y);
            (x.round(), y.round())
        })
        .collect();
    if stroke
        .iter()
        .any(|&(x, y)| !x.is_finite() || !y.is_finite())
    {
        return None;
    }
    let detected = if function_only {
        None
    } else {
        shape(&stroke, view, edges)
    };
    let Some(detected) = detected else {
        let data = function_data(&stroke, view)?;
        let name = next_label(Kind::Function, |name| c.id(name).is_some());
        let mut line = format!("{name} = Function({{");
        for (i, value) in data.iter().enumerate() {
            if i > 0 {
                line.push_str(", ");
            }
            write!(line, "{value}").unwrap();
        }
        line.push_str("})");
        return Some((vec![line], Vec::new()));
    };

    let mut lines = Vec::new();
    let mut points: Vec<String> = Vec::new();
    let mut add = |(x, y): Point| {
        let name = next_label(Kind::Point, |name| {
            c.id(name).is_some() || points.iter().any(|p| p == name)
        });
        lines.push(format!("{name} = ({x}, {y})"));
        points.push(name.clone());
        name
    };
    let mut hidden = Vec::new();
    let definition = match detected {
        Shape::Segment([a, b]) => {
            let (a, b) = (add(a), add(b));
            let name = next_label(Kind::Segment, |name| c.id(name).is_some());
            format!("{name} = Segment({a}, {b})")
        }
        Shape::Polygon(vertices) => {
            let name = polygon_label(vertices.len(), |name| c.id(name).is_some());
            let vertices: Vec<_> = vertices.into_iter().map(add).collect();
            format!("{name} = Polygon({})", vertices.join(", "))
        }
        Shape::Circle(center, radius) => {
            let center = add(center);
            let name = next_label(Kind::Circle, |name| c.id(name).is_some());
            hidden.push(center.clone());
            format!("{name} = Circle({center}, {radius})")
        }
        Shape::Ellipse([a, b, p]) | Shape::Hyperbola([a, b, p]) => {
            let command = if matches!(detected, Shape::Hyperbola(_)) {
                "Hyperbola"
            } else {
                "Ellipse"
            };
            let (a, b, p) = (add(a), add(b), add(p));
            let name = next_label(Kind::Conic, |name| c.id(name).is_some());
            hidden.extend([a.clone(), b.clone(), p.clone()]);
            let style = geo_kernel::script::saved::Property::DrawingStyle {
                label: name.clone(),
                style: geo_kernel::kernel::DrawingStyle {
                    show_label: false,
                    line_thickness: geo_kernel::kernel::DrawingStyle::GRAPHICS_THICKNESS,
                    ..Default::default()
                },
            };
            lines.push(format!("{name} = {command}({a}, {b}, {p})"));
            style.to_string()
        }
    };
    lines.push(definition);
    Some((lines, hidden))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Camera;

    #[test]
    fn refuses_oversize_stroke_and_function_pixel_span() {
        let view = Camera::STANDARD.transform(400.0, 400.0);
        let construction = Construction::new();
        let stroke: Vec<_> = (0..=MAX_STROKE_SAMPLES)
            .map(|i| (i as f64 / 50.0, 0.0))
            .collect();
        assert!(recognize(&construction, &stroke, &view, false, &mut Edges::default()).is_none());
        assert!(recognize(
            &construction,
            &[(0.0, 0.0), (1e8, 1.0)],
            &view,
            true,
            &mut Edges::default()
        )
        .is_none());
    }

    /// Two strokes of two sides each close a rectangle: the first stroke's
    /// sides wait in the queue (`tryPolygon`, `try_rectangle`).
    #[test]
    fn a_later_stroke_closes_the_sides_of_an_earlier_one() {
        let view = Camera::STANDARD.transform(400.0, 400.0);
        let c = Construction::new();
        let path = |corners: &[Point]| -> Vec<Point> {
            corners
                .windows(2)
                .flat_map(|e| {
                    (0..20).map(move |i| {
                        let t = f64::from(i) / 20.0;
                        (
                            e[0].0 + (e[1].0 - e[0].0) * t,
                            e[0].1 + (e[1].1 - e[0].1) * t,
                        )
                    })
                })
                .chain(corners.last().copied())
                .collect()
        };
        let mut edges = Edges::default();
        let first = recognize(
            &c,
            &path(&[(0.0, 0.0), (3.0, 0.0), (3.0, 2.0)]),
            &view,
            false,
            &mut edges,
        );
        assert!(!first.is_some_and(|(lines, _)| lines.iter().any(|l| l.contains("Polygon("))));
        assert_eq!(edges.len, 2);
        let (lines, _) = recognize(
            &c,
            &path(&[(3.0, 2.0), (0.0, 2.0), (0.0, 0.0)]),
            &view,
            false,
            &mut edges,
        )
        .unwrap();
        assert!(lines.iter().any(|l| l.contains("Polygon(")), "{lines:?}");
        assert_eq!(edges.len, 0);
        // the same second stroke alone makes no polygon
        let alone = recognize(
            &c,
            &path(&[(3.0, 2.0), (0.0, 2.0), (0.0, 0.0)]),
            &view,
            false,
            &mut Edges::default(),
        );
        assert!(!alone.is_some_and(|(lines, _)| lines.iter().any(|l| l.contains("Polygon("))));
    }

    #[test]
    fn recognizes_triangle_circle_and_ellipse_from_closed_strokes() {
        let view = Camera::STANDARD.transform(400.0, 400.0);
        let c = Construction::new();
        let angles = (0..=40).map(|i| i as f64 * std::f64::consts::TAU / 40.0);
        let circle: Vec<_> = angles.clone().map(|a| (a.cos(), a.sin())).collect();
        let ellipse: Vec<_> = angles.map(|a| (2.0 * a.cos(), a.sin())).collect();
        let corners = [(0.0, 0.0), (2.0, 0.0), (1.0, 2.0), (0.0, 0.0)];
        let triangle: Vec<_> = corners
            .windows(2)
            .flat_map(|e| {
                (0..=8).map(move |i| {
                    let t = i as f64 / 8.0;
                    (
                        e[0].0 * (1.0 - t) + e[1].0 * t,
                        e[0].1 * (1.0 - t) + e[1].1 * t,
                    )
                })
            })
            .collect();
        for (stroke, command) in [
            (triangle, "Polygon("),
            (circle, "Circle("),
            (ellipse, "Ellipse("),
        ] {
            let (lines, _) = recognize(&c, &stroke, &view, false, &mut Edges::default()).unwrap();
            assert!(lines.iter().any(|line| line.contains(command)), "{lines:?}");
        }
        assert!(recognize(
            &c,
            &[(0.0, 0.0), (1.0, 1.0), (0.0, 0.0)],
            &view,
            true,
            &mut Edges::default()
        )
        .is_none());
    }
}

#[cfg(test)]
#[test]
fn round_one_freehand_fits_an_open_hyperbola() {
    let view = crate::view::Camera::STANDARD.transform(892.0, 747.0);
    let points: Vec<_> = (-15..=15)
        .map(|i| {
            let t = f64::from(i) / 8.0;
            (2.0 + t.cosh(), t.sinh())
        })
        .collect();
    let mut wb = crate::workbench::Workbench::default();
    wb.recognize_stroke(&points, &view, false).unwrap();
    let c = wb.construction();
    assert!(c.ids().any(|id| c
        .conic(id)
        .is_some_and(|d| d.ty == geo_kernel::ConicType::Hyperbola)));
    assert!(wb.undo());
    assert!(wb.construction().is_empty());
}

/// `EuclidianPenFreehandTest`, with the same screen points.
#[cfg(test)]
#[test]
fn upstream_freehand_pen_scenarios() {
    let view = crate::view::Camera::STANDARD.transform(400.0, 400.0);
    let c = Construction::new();
    let segment = [(10.0, 10.0), (15.0, 15.0), (20.0, 20.0)];
    let octagon = [
        (0.0, 10.0),
        (7.0, 7.0),
        (10.0, 0.0),
        (7.0, -7.0),
        (0.0, -10.0),
        (-7.0, -7.0),
        (-10.0, 0.0),
        (-7.0, 7.0),
    ];
    let made = |stroke: &[Point], function_only| {
        recognize(&c, stroke, &view, function_only, &mut Edges::default())
            .map(|(lines, _)| lines.join("\n"))
    };
    // freehandPenShouldRecognizeSegment
    assert!(made(&segment, false).unwrap().contains("Segment("));
    // restrictedFreehandPenShouldRecognizeFunction
    assert!(made(&segment, true).unwrap().contains("Function"));
    // freehandPenShouldRecognizeConic
    assert!(made(&octagon, false).unwrap().contains("Circle("));
    // restrictedFreehandPenShouldFailRecognizingConic
    assert!(made(&octagon, true).is_none());
}

#[cfg(test)]
#[test]
fn the_conic_fit_takes_the_smallest_singular_vector_of_the_samples() {
    // (x − 1)²/9 + (y − 2)²/4 = 1, sampled at 40 points
    let ellipse: Vec<Point> = (0..40)
        .map(|i| {
            let t = f64::from(i) * std::f64::consts::TAU / 40.0;
            (1.0 + 3.0 * t.cos(), 2.0 + 2.0 * t.sin())
        })
        .collect();
    let Some(Shape::Ellipse([f0, f1, p])) = conic(&ellipse) else {
        panic!("an ellipse")
    };
    let e = 5f64.sqrt();
    let near = |a: Point, b: Point| distance(a, b) < 1e-6;
    assert!(
        (near(f0, (1.0 - e, 2.0)) && near(f1, (1.0 + e, 2.0)))
            || (near(f0, (1.0 + e, 2.0)) && near(f1, (1.0 - e, 2.0))),
        "{f0:?} {f1:?}"
    );
    // the point of the ellipse closest to the origin
    let on = ((p.0 - 1.0) / 3.0).powi(2) + ((p.1 - 2.0) / 2.0).powi(2);
    assert!((on - 1.0).abs() < 1e-9 && p.0 < 1.0 && p.1 < 2.0, "{p:?}");
    // x² − y² = 1 on both sides of one branch
    let hyperbola: Vec<Point> = (-20..=20)
        .map(|i| {
            let t = f64::from(i) / 10.0;
            (t.cosh(), t.sinh())
        })
        .collect();
    let Some(Shape::Hyperbola([f0, f1, p])) = conic(&hyperbola) else {
        panic!("a hyperbola")
    };
    let e = 2f64.sqrt();
    assert!(near((f0.0.abs(), f0.1), (e, 0.0)) && near((f1.0.abs(), f1.1), (e, 0.0)));
    assert!(near(p, (1.0, 0.0)) || near(p, (-1.0, 0.0)), "{p:?}");
    // a parabola has no half axes and gives no conic (`makeAConic`)
    let parabola: Vec<Point> = (-20..=20)
        .map(|i| {
            let x = f64::from(i) / 10.0;
            (x, x * x)
        })
        .collect();
    assert!(conic(&parabola).is_none());
}
