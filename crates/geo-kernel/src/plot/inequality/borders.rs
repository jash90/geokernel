//! Draw Boolean regions from the paths of their component borders.

use super::{Construction, Drawing, Frame, Id};
use crate::expr::inequality::{drawing_borders, DrawingBorder};
use crate::expr::IntersectionWork;
use crate::plot::{conic, cut, function, implicit, Path, PAD};
use crate::svg::View;

type Point = (f64, f64);

pub(super) fn draw(c: &Construction, id: Id, frame: &Frame) -> Option<Drawing> {
    let work = IntersectionWork::new();
    let drawing = drawing_borders(c, id, &work)?;
    let extended = frame.visible(PAD);
    let mut borders = Vec::new();
    for (shape, strict) in drawing.shapes {
        let paths = match shape {
            DrawingBorder::Line(line) => conic::line_paths(line, frame),
            DrawingBorder::Conic(matrix) => {
                let mut d = crate::ConicData::new();
                d.set_matrix(matrix);
                conic::plot(&d, frame).paths
            }
            DrawingBorder::Parametric { of_y, evaluate } => {
                let mut at = |t| {
                    let v = evaluate(t);
                    if of_y {
                        [v, t]
                    } else {
                        [t, v]
                    }
                };
                let range = if of_y {
                    (extended.ymin, extended.ymax)
                } else {
                    (extended.xmin, extended.xmax)
                };
                function::parametric(&mut at, frame, range).paths
            }
            DrawingBorder::Implicit(coefficients) => {
                if !work.charge(coefficients.iter().map(|row| row.len() as u64).sum::<u64>() * 128)
                {
                    return None;
                }
                implicit::plot(&coefficients, frame)
            }
        };
        borders.extend(paths.into_iter().map(|path| (path, strict)));
        if work.exhausted() {
            return None;
        }
    }

    let target = super::plane_fill_value(c, id, || drawing.implicit_root);
    let contains = |x, y| {
        let (x, y) = frame.screen_to_world(x, y);
        work.sample_system(c, id, x, &[y]) == target
    };
    let fill = fill_from_borders(&borders, frame, &work, contains)?;
    (!work.exhausted()).then_some(Drawing { fill, borders })
}

#[derive(Clone, Copy)]
struct Edge {
    a: Point,
    b: Point,
}

impl Edge {
    fn y(self, x: f64) -> f64 {
        let t = (x - self.a.0) / (self.b.0 - self.a.0);
        self.a.1 + t * (self.b.1 - self.a.1)
    }
}

/// Split the view at each vertex and crossing. Within a strip the edges
/// retain their order, so each gap is one trapezoid of the Boolean region.
fn fill_from_borders(
    borders: &[(Path, bool)],
    frame: &Frame,
    work: &IntersectionWork,
    contains: impl Fn(f64, f64) -> bool,
) -> Option<Vec<Path>> {
    let rect = View {
        xmin: 0.0,
        ymin: 0.0,
        xmax: frame.width(),
        ymax: frame.height(),
    };
    let mut cuts = vec![0.0, rect.xmax];
    let mut edges = Vec::new();
    for pair in borders.iter().flat_map(|(path, _)| path.windows(2)) {
        if !work.charge(1) {
            return None;
        }
        let Some((a, b, _, _)) = cut(pair[0], pair[1], &rect) else {
            continue;
        };
        let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        cuts.extend([a.0, b.0]);
        if b.0 - a.0 > 1e-8 {
            edges.push(Edge { a, b });
        }
    }
    sort_cuts(&mut cuts);
    edges.sort_by(|a, b| a.a.0.total_cmp(&b.a.0));
    let mut remaining = edges.into_iter().peekable();
    let mut active: Vec<Edge> = Vec::new();
    let mut fill = Vec::new();
    let mut crossings = Vec::new();
    let mut levels = Vec::new();
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let middle = a.midpoint(b);
        active.retain(|edge| edge.b.0 > middle);
        while let Some(edge) = remaining.next_if(|e| e.a.0 < middle) {
            if edge.b.0 > middle {
                active.push(edge);
            }
        }
        if !work.charge((active.len() * active.len() + 1) as u64) {
            return None;
        }
        crossings.clear();
        crossings.extend([a, b]);
        for (i, p) in active.iter().enumerate() {
            for q in &active[..i] {
                let left = p.y(a) - q.y(a);
                let right = p.y(b) - q.y(b);
                if (left < 0.0 && right > 0.0) || (left > 0.0 && right < 0.0) {
                    crossings.push(a + (b - a) * left / (left - right));
                }
            }
        }
        sort_cuts(&mut crossings);
        for span in crossings.windows(2) {
            let (left, right) = (span[0], span[1]);
            let x = left.midpoint(right);
            levels.clear();
            levels.extend(active.iter().map(|edge| {
                let y = |x| edge.y(x).clamp(0.0, rect.ymax);
                [y(x), y(left), y(right)]
            }));
            levels.extend([[0.0; 3], [rect.ymax; 3]]);
            levels.sort_by(|a, b| a[0].total_cmp(&b[0]));
            for pair in levels.windows(2) {
                let (top, bottom) = (pair[0], pair[1]);
                if bottom[0] - top[0] > 1e-8 && contains(x, top[0].midpoint(bottom[0])) {
                    fill.push(vec![
                        (left, top[1]),
                        (right, top[2]),
                        (right, bottom[2]),
                        (left, bottom[1]),
                    ]);
                }
            }
            if work.exhausted() {
                return None;
            }
        }
    }
    Some(fill)
}

fn sort_cuts(cuts: &mut Vec<f64>) {
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(expression: &str) -> Drawing {
        let c = crate::script::load(&format!("r(x,y) = {expression}")).unwrap();
        let frame = Frame::fit(
            View {
                xmin: -2.0,
                xmax: 2.0,
                ymin: -2.0,
                ymax: 2.0,
            },
            200.0,
            200.0,
        );
        draw(&c, c.id("r").unwrap(), &frame).unwrap()
    }

    fn area(drawing: &Drawing) -> f64 {
        drawing
            .fill
            .iter()
            .map(|poly| {
                poly.iter()
                    .zip(poly.iter().cycle().skip(1))
                    .map(|(a, b)| a.0 * b.1 - a.1 * b.0)
                    .sum::<f64>()
                    / 2.0
            })
            .sum()
    }

    #[test]
    fn a_conic_and_line_cut_a_half_disc_with_both_borders() {
        let drawing = region("x^2 + y^2 <= 1 && x > 0");
        assert_eq!(drawing.borders.len(), 2);
        assert!(drawing
            .borders
            .iter()
            .any(|(path, strict)| *strict && path.len() == 2));
        let want = std::f64::consts::PI * 1250.0;
        assert!((area(&drawing) - want).abs() < 30.0);
    }

    #[test]
    fn parametric_borders_fill_the_region_between_their_crossings() {
        let drawing = region("y >= x^2 && y < 1");
        assert_eq!(drawing.borders.len(), 2);
        let want = 4.0 / 3.0 * 2500.0;
        assert!((area(&drawing) - want).abs() < 40.0);
    }

    #[test]
    fn the_implicit_fill_exception_is_for_the_supported_root_only() {
        for (expression, expected) in [
            ("x^9 + y^9 < 1", true),
            ("x^10 + y^4 < 1", false),
            ("x^4 + y^10 < 1", false),
            ("x^4 + y < 1", false),
            ("x^4 + y^4 < 1 && x > 0", false),
            ("x^4 + y^4 < 1 && 1 < 2", false),
        ] {
            let c = crate::script::load(&format!("f(x,y) = {expression}")).unwrap();
            let work = IntersectionWork::new();
            assert_eq!(
                crate::expr::inequality::implicit_root(&c, c.id("f").unwrap(), &work),
                expected,
                "{expression}"
            );
        }
    }
}
