// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawTurtle.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! What a view draws of a turtle: the path the playback has reached and the
//! animal at its end. Screen coordinates have their y axis down.

use super::{Turtle, TurtleStep};

type Point = (f64, f64);

/// Where the animal is on the screen and how far it has turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Point,
    /// Radians, anticlockwise.
    pub angle: f64,
}

/// The size of the bounds of the animal (`imageSize`).
pub const IMAGE_SIZE: f64 = 10.0;

const RADIUS: f64 = 8.0;

/// An ellipse of the animal, turned with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    pub center: Point,
    pub radii: Point,
    pub fill: [u8; 3],
    /// Whether the pen colour outlines it.
    pub outlined: bool,
}

/// `GeoGebraColorConstants.NEUTRAL_900`, the colour of the pen and the lines.
pub const PEN_COLOR: [u8; 3] = [28, 28, 31];

impl Pose {
    /// A point of the animal on the screen.
    pub fn place(&self, (x, y): Point) -> Point {
        let (sin, cos) = self.angle.sin_cos();
        (
            1.0 + self.at.0 + x * cos + y * sin,
            self.at.1 - x * sin + y * cos,
        )
    }

    /// The legs, as lines from the middle of the animal.
    pub fn legs(&self) -> [[Point; 2]; 4] {
        let (back_x, back_y) = (1.3 * RADIUS * 0.75f64.sqrt(), 1.3 * RADIUS * 0.5);
        let front = 1.2 * RADIUS * std::f64::consts::FRAC_1_SQRT_2;
        [
            (-back_x, back_y),
            (-back_x, -back_y),
            (front, front),
            (front, -front),
        ]
        .map(|end| [self.place((0.0, 0.0)), self.place(end)])
    }

    /// The head, the body and the dot of the pen, in drawing order.
    pub fn ellipses(&self) -> [Ellipse; 3] {
        [
            Ellipse {
                center: self.place((RADIUS, 0.0)),
                radii: (3.0, 3.0),
                fill: [128; 3],
                outlined: true,
            },
            Ellipse {
                center: self.place((0.0, -0.1 * RADIUS)),
                radii: (RADIUS, 0.9 * RADIUS),
                fill: [0, 255, 0],
                outlined: true,
            },
            Ellipse {
                center: self.place((0.0, 0.0)),
                radii: (3.0, 3.0),
                fill: PEN_COLOR,
                outlined: false,
            },
        ]
    }
}

impl Turtle {
    /// The steps a drawing walks.
    pub fn drawn_steps(&self) -> usize {
        self.steps.len().min(self.completed.saturating_add(1))
    }

    /// Walks the path the playback has reached. `line` gets each line the
    /// pen draws, in the coordinates of `screen`, and whether it goes on
    /// from the line before. `None` when nothing of the turtle is drawn.
    pub fn walk(
        &self,
        screen: impl Fn(f64, f64) -> Point,
        mut line: impl FnMut(Point, Point, bool),
    ) -> Option<Pose> {
        if !self.coords.iter().all(|v| v.is_finite()) {
            return None;
        }
        let finite = |p: Point| p.0.is_finite() && p.1.is_finite();
        let mut at = screen(0.0, 0.0);
        let (mut angle, mut down, mut joined) = (0.0, true, false);
        let mut go = |from: Point, to: Point, down: bool| {
            let draws = down && finite(from) && finite(to);
            if draws {
                line(from, to, joined);
            }
            joined = draws;
        };
        let completed = self.completed.min(self.steps.len());
        for step in &self.steps[..completed] {
            match *step {
                TurtleStep::Move { x, y, .. } => {
                    let to = screen(x, y);
                    go(at, to, down);
                    at = to;
                }
                TurtleStep::Turn { angle: turn, .. } => angle += turn,
                TurtleStep::Pen(pen) => down = pen,
            }
        }
        let progress = self.progress();
        match self.steps.get(completed) {
            Some(&TurtleStep::Move { x, y, .. }) => {
                let to = screen(x, y);
                let to = (
                    at.0 * (1.0 - progress) + to.0 * progress,
                    at.1 * (1.0 - progress) + to.1 * progress,
                );
                go(at, to, down);
                at = to;
            }
            Some(&TurtleStep::Turn { angle: turn, .. }) => angle += turn * progress,
            // a pen takes no time: it is never drawn in part
            Some(TurtleStep::Pen(_)) | None => {}
        }
        (finite(at) && angle.is_finite()).then_some(Pose { at, angle })
    }

    /// The lines of the path inside the screen rectangle `[left, top, right,
    /// bottom]`, as polylines. Points nearer than a tenth of a pixel to the
    /// one before are left out.
    pub fn runs(
        &self,
        screen: impl Fn(f64, f64) -> Point,
        bounds: [f64; 4],
        mut run: impl FnMut(&[Point]),
    ) -> Option<Pose> {
        let mut points: Vec<Point> = Vec::new();
        let mut last = None;
        let mut flush = |points: &mut Vec<Point>, last: Option<Point>| {
            if let Some(end) = last.filter(|end| points.last() != Some(end)) {
                points.push(end);
            }
            if points.len() > 1 {
                run(points);
            }
            points.clear();
        };
        let pose = self.walk(screen, |from, to, joined| {
            let Some([a, b]) = clip(from, to, bounds) else {
                flush(&mut points, last.take());
                return;
            };
            if !joined || points.is_empty() || a != from {
                flush(&mut points, last.take());
                points.push(a);
            }
            let near = points
                .last()
                .is_some_and(|p| (p.0 - b.0).abs() < 0.1 && (p.1 - b.1).abs() < 0.1);
            if !near {
                points.push(b);
            }
            last = Some(b);
            if b != to {
                flush(&mut points, last.take());
            }
        });
        flush(&mut points, last);
        pose
    }
}

/// The part of a line inside `[left, top, right, bottom]`; an end that is
/// inside stays as it is.
pub fn clip(from: Point, to: Point, [x0, y0, x1, y1]: [f64; 4]) -> Option<[Point; 2]> {
    let inside = |p: Point| p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1;
    if inside(from) && inside(to) {
        return Some([from, to]);
    }
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if !(dx.is_finite() && dy.is_finite()) {
        return None;
    }
    let (mut first, mut last) = (0.0f64, 1.0f64);
    for (d, start, low, high) in [(dx, from.0, x0, x1), (dy, from.1, y0, y1)] {
        if d == 0.0 {
            if start < low || start > high {
                return None;
            }
            continue;
        }
        let (a, b) = ((low - start) / d, (high - start) / d);
        first = first.max(a.min(b));
        last = last.min(a.max(b));
    }
    if first > last {
        return None;
    }
    let at = |s: f64| {
        (
            (from.0 + s * dx).clamp(x0, x1),
            (from.1 + s * dy).clamp(y0, y1),
        )
    };
    Some([
        if inside(from) { from } else { at(first) },
        if inside(to) { to } else { at(last) },
    ])
}

#[cfg(test)]
mod tests {
    use super::super::TurtleCommand;
    use super::*;
    use crate::kernel::Construction;

    const VIEW: [f64; 4] = [0.0, 0.0, 100.0, 100.0];

    fn screen(x: f64, y: f64) -> Point {
        (50.0 + 10.0 * x, 50.0 - 10.0 * y)
    }

    fn played(commands: &[TurtleCommand], seconds: f64) -> Turtle {
        let mut c = Construction::new();
        let id = c.add_turtle("T").unwrap();
        for &command in commands {
            c.command_turtle(id, command).unwrap();
        }
        c.set_animation_running(true);
        for _ in 0..(seconds * 10.0) as usize {
            c.animate(10.0);
        }
        c.turtle(id).unwrap().clone()
    }

    fn runs(turtle: &Turtle) -> (Vec<Vec<Point>>, Option<Pose>) {
        let mut out = Vec::new();
        let pose = turtle.runs(screen, VIEW, |run| out.push(run.to_vec()));
        (out, pose)
    }

    #[test]
    fn a_path_is_drawn_as_far_as_it_is_played() {
        let commands = [
            TurtleCommand::Forward(2.0),
            TurtleCommand::Pen(false),
            TurtleCommand::Forward(1.0),
            TurtleCommand::Pen(true),
            TurtleCommand::Forward(1.0),
        ];
        let (none, pose) = runs(&played(&commands, 0.0));
        assert!(none.is_empty());
        assert_eq!(pose.unwrap().at, (50.0, 50.0));
        let (half, pose) = runs(&played(&commands, 1.0));
        assert_eq!(half.len(), 1);
        assert!((pose.unwrap().at.0 - 60.0).abs() < 1e-6);
        let (all, pose) = runs(&played(&commands, 5.0));
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].last(), Some(&(90.0, 50.0)));
        assert_eq!(pose.unwrap().at, (90.0, 50.0));
    }

    #[test]
    fn far_and_undefined_places_draw_no_huge_line() {
        for far in [1e300, f64::MAX] {
            let turtle = played(
                &[
                    TurtleCommand::Coords(far, 0.0),
                    TurtleCommand::Coords(0.0, 1.0),
                ],
                1.0,
            );
            let (lines, _) = runs(&turtle);
            assert!(lines.is_empty());
        }
        let turtle = played(
            &[
                TurtleCommand::Coords(1000.0, 0.0),
                TurtleCommand::Forward(-2000.0),
            ],
            3000.0,
        );
        let (lines, _) = runs(&turtle);
        let [line] = lines.as_slice() else {
            panic!("one line crosses the view")
        };
        assert_eq!(line[0], (100.0, 50.0));
        assert!(line[1].0.abs() < 1e-6 && line[1].1 == 50.0);
        let lost = played(&[TurtleCommand::Forward(f64::NAN)], 1.0);
        assert_eq!(runs(&lost), (Vec::new(), None));
        // it comes back
        let back = played(
            &[
                TurtleCommand::Coords(f64::NAN, 1.0),
                TurtleCommand::Coords(1.0, 1.0),
            ],
            1.0,
        );
        assert_eq!(runs(&back).1.unwrap().at, (60.0, 40.0));
    }

    #[test]
    fn lines_are_cut_at_the_view() {
        assert_eq!(clip((-10.0, 5.0), (-1.0, 5.0), VIEW), None);
        assert_eq!(
            clip((10.0, 5.0), (20.0, 5.0), VIEW),
            Some([(10.0, 5.0), (20.0, 5.0)])
        );
        assert_eq!(
            clip((-50.0, 50.0), (150.0, 50.0), VIEW),
            Some([(0.0, 50.0), (100.0, 50.0)])
        );
        assert_eq!(clip((-f64::MAX, 0.0), (f64::MAX, 0.0), VIEW), None);
    }
}
