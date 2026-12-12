//! The line borders of DrawInequality divide the view into convex cells.

use super::{Construction, Drawing, Frame, Id};
use crate::expr::{inequality, IntersectionWork};
use crate::plot::Path;

pub(super) fn draw(c: &Construction, id: Id, frame: &Frame) -> Option<Drawing> {
    let work = IntersectionWork::new();
    let borders = inequality::linear_borders(c, id, &work)?;
    let rect = [
        (0.0, 0.0),
        (frame.width(), 0.0),
        (frame.width(), frame.height()),
        (0.0, frame.height()),
    ];
    let mut cells = vec![rect.to_vec()];
    let mut paths: Vec<(Path, bool)> = Vec::new();
    for ([a, b, k], strict) in borders {
        let at = |(x, y)| {
            let (x, y) = frame.screen_to_world(x, y);
            a * x + b * y + k
        };
        let mut next = Vec::new();
        for cell in &cells {
            if !work.charge(cell.len() as u64) {
                return None;
            }
            let (left, right, _) = split(cell, at)?;
            next.extend([left, right].into_iter().filter(|cell| cell.len() >= 3));
        }
        cells = next;
        let (_, _, mut path) = split(&rect, at)?;
        path.dedup();
        if path.len() == 2 {
            paths.push((path, strict));
        }
    }
    let target = super::fill_value(c, id);
    cells.retain(|cell| {
        let (x, y) = cell
            .iter()
            .fold((0.0, 0.0), |(x, y), &(a, b)| (x + a, y + b));
        let n = cell.len() as f64;
        let (x, y) = frame.screen_to_world(x / n, y / n);
        work.sample_system(c, id, x, &[y]) == target
    });
    (!work.exhausted()).then_some(Drawing {
        fill: cells,
        borders: paths,
    })
}

/// Clips a convex polygon onto both sides of a single line.
fn split(cell: &[(f64, f64)], value: impl Fn((f64, f64)) -> f64) -> Option<(Path, Path, Path)> {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut border = Vec::new();
    let mut a = *cell.last()?;
    let mut va = value(a);
    for &b in cell {
        let vb = value(b);
        if !va.is_finite() || !vb.is_finite() {
            return None;
        }
        if va != 0.0 && vb != 0.0 && va.is_sign_positive() != vb.is_sign_positive() {
            let magnitude = va.abs().max(vb.abs());
            let u = va.abs() / magnitude;
            let t = u / (u + vb.abs() / magnitude);
            let point = (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
            left.push(point);
            right.push(point);
            border.push(point);
        }
        if vb >= 0.0 {
            left.push(b);
        }
        if vb <= 0.0 {
            right.push(b);
        }
        if vb == 0.0 {
            border.push(b);
        }
        (a, va) = (b, vb);
    }
    Some((left, right, border))
}

#[cfg(test)]
#[test]
fn linear_inequality_uses_the_line_crossings_and_strict_borders() {
    let c = crate::script::load("region(x, y) = x > 0 && y > 0 && x + y <= 1").unwrap();
    let frame = Frame::fit(
        crate::svg::View {
            xmin: -1.0,
            xmax: 1.0,
            ymin: -1.0,
            ymax: 1.0,
        },
        200.0,
        200.0,
    );
    let drawing = draw(&c, c.id("region").unwrap(), &frame).unwrap();
    assert_eq!(drawing.borders.len(), 3);
    assert_eq!(
        drawing.borders.iter().filter(|(_, strict)| *strict).count(),
        2
    );
    assert_eq!(drawing.fill.len(), 1);
    let mut triangle = drawing.fill[0].clone();
    triangle.dedup();
    assert_eq!(triangle.len(), 3);
    for vertex in [(100.0, 0.0), (200.0, 100.0), (100.0, 100.0)] {
        assert!(triangle.contains(&vertex), "{triangle:?}");
    }
}
