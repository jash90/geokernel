//! A region in rows: the inside of contours that may cross themselves or
//! each other, by the even-odd rule of the reference's paths
//! (`GeneralPathClipped` uses `WIND_EVEN_ODD`), and what lies outside it.

use super::region::{Bounds, Point, Triangle};

/// The most edge crossings a region is cut at; past it the rows grow.
const MAX_CROSSINGS: f64 = 100_000.0;
/// The most rows, for an area of any height.
const MAX_ROWS: f64 = 4_096.0;

/// An edge of a contour, from its upper end to its lower end.
struct Edge {
    a: Point,
    b: Point,
    /// The rows whose middle it crosses.
    rows: std::ops::Range<usize>,
}

impl Edge {
    /// Where the edge is at `y`, inside its own ends and the area.
    fn x(&self, y: f64, area: Bounds) -> f64 {
        let ratio = ((y - self.a.1) / (self.b.1 - self.a.1)).clamp(0.0, 1.0);
        // Each term stays finite for ends of any size.
        (self.a.0 * (1.0 - ratio) + self.b.0 * ratio).clamp(area.x0, area.x1)
    }
}

/// The edges of the closed contours that cross the area's rows of `height`.
fn edges(contours: &[Vec<Point>], area: Bounds, height: f64) -> Vec<Edge> {
    let row = |y: f64| {
        // `as` saturates at both ends.
        ((y.clamp(area.y0, area.y1) - area.y0) / height - 0.5).ceil() as usize
    };
    let mut out = Vec::new();
    for contour in contours {
        for (i, &p) in contour.iter().enumerate() {
            let q = contour[(i + 1) % contour.len()];
            if ![p.0, p.1, q.0, q.1].iter().all(|v| v.is_finite()) {
                continue;
            }
            let (a, b) = if p.1 <= q.1 { (p, q) } else { (q, p) };
            let rows = row(a.1)..row(b.1);
            if !rows.is_empty() {
                out.push(Edge { a, b, rows });
            }
        }
    }
    out
}

/// The triangles that cover the inside of the contours in the area, or
/// with `outside` the rest of the area. Contours are closed.
pub(super) fn fill(contours: &[Vec<Point>], area: Bounds, outside: bool) -> Vec<Triangle> {
    let (width, depth) = (area.x1 - area.x0, area.y1 - area.y0);
    if !(width > 0.0 && depth > 0.0 && width.is_finite() && depth.is_finite()) {
        return Vec::new();
    }
    // One row to a point, unless that cuts the edges too often.
    let least = (depth / MAX_ROWS).max(1.0);
    let crossings: f64 = edges(contours, area, least)
        .iter()
        .map(|edge| edge.rows.len() as f64)
        .sum();
    let height = least * (crossings / MAX_CROSSINGS).max(1.0);
    let mut edges = edges(contours, area, height);
    edges.sort_by_key(|edge| edge.rows.start);
    let mut next = 0;
    let mut active: Vec<usize> = Vec::new();
    let mut cuts: Vec<(f64, f64, f64)> = Vec::new();
    let mut out = Vec::new();
    for row in 0..(depth / height).ceil() as usize {
        active.retain(|&i| edges[i].rows.end > row);
        while next < edges.len() && edges[next].rows.start <= row {
            if edges[next].rows.end > row {
                active.push(next);
            }
            next += 1;
        }
        let top = area.y0 + row as f64 * height;
        let bottom = (top + height).min(area.y1);
        let middle = top + height / 2.0;
        cuts.clear();
        cuts.extend(active.iter().map(|&i| {
            let edge = &edges[i];
            (
                edge.x(middle, area),
                edge.x(top, area),
                edge.x(bottom, area),
            )
        }));
        cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
        if outside {
            cuts.insert(0, (area.x0, area.x0, area.x0));
            cuts.push((area.x1, area.x1, area.x1));
        }
        for &[(_, a, d), (_, b, c)] in cuts.as_chunks::<2>().0 {
            // Two sides that meet inside the row do not turn over.
            let (b, c) = (b.max(a), c.max(d));
            if b > a {
                out.push([(a, top), (b, top), (c, bottom)]);
            }
            if c > d {
                out.push([(a, top), (c, bottom), (d, bottom)]);
            }
        }
    }
    out
}

/// Whether the closed outline crosses or touches itself between edges that
/// are not neighbours. Every pair is compared: for short outlines.
pub(super) fn crosses_itself(outline: &[Point]) -> bool {
    let n = outline.len();
    let side = |a: Point, b: Point, p: Point| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    (0..n).any(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        (i + 2..n).any(|j| {
            let k = (j + 1) % n;
            if k == i {
                return false;
            }
            let (c, d) = (outline[j], outline[k]);
            side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Bounds = Bounds {
        x0: 0.0,
        y0: 0.0,
        x1: 200.0,
        y1: 100.0,
    };

    fn area_of(triangles: &[Triangle]) -> f64 {
        triangles
            .iter()
            .map(|[a, b, c]| ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.0)
            .sum()
    }

    fn square(x: f64, y: f64, side: f64) -> Vec<Point> {
        vec![(x, y), (x + side, y), (x + side, y + side), (x, y + side)]
    }

    #[test]
    fn contours_fill_by_the_even_odd_rule() {
        // A square with a square hole, and one that lies beside both.
        let contours = [
            square(10.0, 10.0, 60.0),
            square(30.0, 30.0, 20.0),
            square(120.0, 20.0, 30.0),
        ];
        let want = 3600.0 - 400.0 + 900.0;
        assert!((area_of(&fill(&contours, AREA, false)) - want).abs() < 1e-6);
        assert!((area_of(&fill(&contours, AREA, true)) - (20_000.0 - want)).abs() < 1e-6);
    }

    #[test]
    fn an_outline_that_crosses_itself_fills_both_loops() {
        // A bow tie: two triangles of area 1600 that meet at (100, 50).
        let tie = vec![(60.0, 10.0), (140.0, 90.0), (140.0, 10.0), (60.0, 90.0)];
        assert!(crosses_itself(&tie));
        assert!(!crosses_itself(&square(0.0, 0.0, 10.0)));
        let got = area_of(&fill(&[tie], AREA, false));
        assert!((got - 3200.0).abs() < 100.0, "{got}");
    }

    #[test]
    fn a_large_or_broken_contour_costs_no_more() {
        // Ten thousand long zigzags, with ends that are no numbers.
        let mut contour: Vec<Point> = (0..10_000)
            .map(|i| (f64::from(i % 200), if i % 2 == 0 { -1e9 } else { 1e300 }))
            .collect();
        contour[17] = (f64::NAN, 4.0);
        contour[99] = (f64::INFINITY, 4.0);
        let triangles = fill(&[contour], AREA, false);
        assert!(
            triangles.len() as f64 <= 2.2 * MAX_CROSSINGS,
            "{}",
            triangles.len()
        );
        assert!(triangles
            .iter()
            .flatten()
            .all(|p| p.0.is_finite() && p.1.is_finite()));
        assert!(fill(&[], AREA, false).is_empty());
        assert!((area_of(&fill(&[], AREA, true)) - 20_000.0).abs() < 1e-6);
    }
}
