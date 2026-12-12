//! Coverage masks for the basic shapes in a GIF. Java2D samples eight rows
//! per pixel and counts spans in units of 1/256 of a pixel across each row.

use crate::gif::Frame;
use eframe::egui::epaint::PaintCallback;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::ops::{Add, Mul, Sub};
use std::sync::Arc;

const X_SAMPLES: i32 = 256;
const Y_SAMPLES: i32 = 8;
const SAMPLES: i32 = X_SAMPLES * Y_SAMPLES;
const QUARTER_TANGENT: f64 = 0.552_284_749_830_793_3;

#[derive(Clone, Copy)]
struct Point(f64, f64);

impl Point {
    fn from_screen(at: Pos2) -> Self {
        Self(f64::from(at.x), f64::from(at.y))
    }

    fn length(self) -> f64 {
        self.0.hypot(self.1)
    }

    fn turn(self) -> Self {
        Self(-self.1, self.0)
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0, self.1 + rhs.1)
    }
}

impl Sub for Point {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0, self.1 - rhs.1)
    }
}

impl Mul<f64> for Point {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self {
        Self(self.0 * rhs, self.1 * rhs)
    }
}

#[derive(Clone, Copy)]
struct Edge(Point, Point);

#[derive(Default)]
struct Path(Vec<Edge>);

impl Path {
    fn line(&mut self, a: Point, b: Point) {
        if a.1 != b.1 {
            self.0.push(Edge(a, b));
        }
    }

    fn cubic(&mut self, [start, p1, p2, end]: [Point; 4]) {
        let c = (p1 - start) * 3.0;
        let b = (p2 - p1) * 3.0 - c;
        let a = end - start - b - c;
        let mut t = 0.0;
        let mut step = 0.25;
        let mut from = start;
        // The chord length is controlled by the second difference of the
        // cubic, in screen pixels. Steps stay on a dyadic grid.
        let bend = |t, step| {
            let Point(x, y) = (a * (6.0 * (t + step)) + b * 2.0) * (step * step);
            x.abs() + y.abs()
        };
        while t < 1.0 {
            while t + 2.0 * step <= 1.0 && t % (2.0 * step) == 0.0 && bend(t, step) <= 0.2 {
                step *= 2.0;
            }
            while step > 1.0 / 1024.0 && bend(t, step) >= 1.0 {
                step *= 0.5;
            }
            t += step;
            let to = if t < 1.0 {
                ((a * t + b) * t + c) * t + start
            } else {
                end
            };
            self.line(from, to);
            from = to;
        }
    }

    fn ellipse(&mut self, center: Point, radii: Vec2, offset: f64) {
        let rx = f64::from(radii.x);
        let ry = f64::from(radii.y);
        if rx + offset <= 0.0 || ry + offset <= 0.0 {
            return;
        }
        let mut axes = [
            (Point(rx, 0.0), Point(1.0, 0.0)),
            (Point(0.0, ry), Point(0.0, 1.0)),
            (Point(-rx, 0.0), Point(-1.0, 0.0)),
            (Point(0.0, -ry), Point(0.0, -1.0)),
        ];
        for _ in 0..4 {
            let [(u, nu), (v, nv), ..] = axes;
            let start = u + nu * offset;
            let end = v + nv * offset;

            // Match the endpoints, their tangents and the offset at the
            // midpoint. The orthogonal axes determine both control points.
            let diagonal = nu * v.length() + nv * u.length();
            let midpoint = (u + v) * ((1.0 + 0.75 * QUARTER_TANGENT) * 0.5)
                + diagonal * (offset / diagonal.length());
            let tangents = (midpoint * 2.0 - start - end) * (4.0 / 3.0);
            let along = |axis: Point| axis * (tangents.0 * axis.0 + tangents.1 * axis.1);
            let mut curve = [start, start + along(nv), end + along(nu), end];
            if offset < 0.0 {
                curve.reverse();
            }
            self.cubic(curve.map(|p| center + p));
            axes.rotate_left(1);
        }
    }

    fn cap(&mut self, center: Point, side: Point, along: Point) {
        for (u, v) in [(side, along), (along, side * -1.0)] {
            self.cubic([
                center + u,
                center + u + v * QUARTER_TANGENT,
                center + v + u * QUARTER_TANGENT,
                center + v,
            ]);
        }
    }
}

pub(super) struct Mask {
    path: Path,
    ink: Color32,
}

impl Mask {
    fn add(painter: &Painter, bounds: Rect, path: Path, ink: Color32) {
        if !path.0.is_empty() && ink.a() != 0 && painter.clip_rect().intersects(bounds) {
            painter.add(Shape::Callback(PaintCallback {
                rect: bounds,
                callback: Arc::new(Self { path, ink }),
            }));
        }
    }

    pub(super) fn paint(&self, frame: &mut Frame, clip: Rect, bounds: Rect, scale: f32) {
        let rect = bounds.intersect(clip);
        let limit = |v: f32, end: usize| (v * scale).clamp(0.0, end as f32);
        let left = limit(rect.min.x.floor(), frame.width) as usize;
        let right = limit(rect.max.x.ceil(), frame.width) as usize;
        let top = limit(rect.min.y.floor(), frame.height) as usize;
        let bottom = limit(rect.max.y.ceil(), frame.height) as usize;
        if left >= right || top >= bottom {
            return;
        }
        let mut row = vec![0; right - left + 1];
        let mut crossings = Vec::new();
        let [red, green, blue, alpha] = self.ink.to_array().map(i32::from);
        let multiply = |a, b| (a * b + 127) / 255;
        let scale = f64::from(scale);
        for y in top..bottom {
            row.fill(0);
            for sy in 0..Y_SAMPLES {
                let sample_y = (y as f64 + (f64::from(sy) + 0.5) / f64::from(Y_SAMPLES)) / scale;
                crossings.clear();
                for &Edge(Point(ax, ay), Point(bx, by)) in &self.path.0 {
                    if ay.min(by) <= sample_y && sample_y < ay.max(by) {
                        let x = ax + (sample_y - ay) * (bx - ax) / (by - ay);
                        crossings.push((x * scale * f64::from(X_SAMPLES) - 0.5).ceil() as i32);
                    }
                }
                crossings.sort_unstable();
                let lo = left as i32 * X_SAMPLES;
                let hi = right as i32 * X_SAMPLES;
                for &[start, end] in crossings.as_chunks::<2>().0 {
                    let a = start.clamp(lo, hi) - lo;
                    let b = end.clamp(lo, hi) - lo;
                    let (first, last) = ((a / X_SAMPLES) as usize, (b / X_SAMPLES) as usize);
                    let (head, tail) = (a % X_SAMPLES, b % X_SAMPLES);
                    if first == last {
                        row[first] += tail - head;
                        if first + 1 < row.len() {
                            row[first + 1] -= tail - head;
                        }
                        continue;
                    }
                    row[first] += X_SAMPLES - head;
                    row[first + 1] += head;
                    row[last] += tail - X_SAMPLES;
                    if last + 1 < row.len() {
                        row[last + 1] -= tail;
                    }
                }
            }
            let start = y * frame.width + left;
            let mut sum = 0;
            for (pixel, delta) in frame.pixels[start..start + right - left]
                .iter_mut()
                .zip(&row)
            {
                sum += delta;
                if sum == 0 {
                    continue;
                }
                let coverage = (sum * 255 + SAMPLES / 4) / SAMPLES;
                let rest = 255 - multiply(alpha, coverage);
                for (channel, ink) in pixel.iter_mut().zip([red, green, blue]) {
                    *channel = (multiply(ink, coverage) + multiply(i32::from(*channel), rest))
                        .min(255) as u8;
                }
            }
        }
    }
}

pub(crate) fn ellipse(painter: &Painter, center: Pos2, radii: Vec2, fill: Color32, stroke: Stroke) {
    if !center.is_finite() || !radii.is_finite() || radii.x <= 0.0 || radii.y <= 0.0 {
        return;
    }
    let half = stroke.width / 2.0;
    let bounds = Rect::from_center_size(center, radii * 2.0).expand(half);
    if !painter.clip_rect().intersects(bounds) {
        return;
    }
    let center = Point::from_screen(center);
    if fill.a() != 0 {
        let mut path = Path::default();
        path.ellipse(center, radii, 0.0);
        Mask::add(painter, bounds, path, fill);
    }
    if half > 0.0 && stroke.color.a() != 0 {
        let mut path = Path::default();
        path.ellipse(center, radii, f64::from(half));
        path.ellipse(center, radii, -f64::from(half));
        Mask::add(painter, bounds, path, stroke.color);
    }
}

pub(crate) fn segment(painter: &Painter, [start, end]: [Pos2; 2], stroke: Stroke) {
    if stroke.is_empty() || !start.is_finite() || !end.is_finite() {
        return;
    }
    let half = stroke.width / 2.0;
    let bounds = Rect::from_two_pos(start, end).expand(half);
    if !painter.clip_rect().intersects(bounds) {
        return;
    }
    if start == end {
        ellipse(
            painter,
            start,
            Vec2::splat(half),
            stroke.color,
            Stroke::NONE,
        );
        return;
    }
    let (a, b) = (Point::from_screen(start), Point::from_screen(end));
    let delta = b - a;
    let along = delta * (f64::from(half) / delta.length());
    let side = along.turn();
    let mut path = Path::default();
    path.cap(a, side, along * -1.0);
    path.line(a - side, b - side);
    path.cap(b, side * -1.0, along);
    path.line(b + side, a + side);
    Mask::add(painter, bounds, path, stroke.color);
}
