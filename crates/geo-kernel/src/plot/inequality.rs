// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawInequality.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/plot/implicit/BernsteinCurveFiller.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Bounded screen sampling of the area of a Boolean function, and the
//! bands of a Boolean function of one variable.

use super::Frame;
use crate::{Construction, Id};

/// The paths of the borders in a planar inequality. The flag marks a
/// strict comparison, which uses a dashed stroke.
pub fn planar_borders(c: &Construction, id: Id, frame: &Frame) -> Vec<(super::Path, bool)> {
    if !c.draws_inequality(id) {
        return Vec::new();
    }
    let deadline = crate::expr::work_done().saturating_add(super::DRAW_DEADLINE);
    crate::expr::with_work_deadline(deadline, || {
        crate::expr::inequality::draw_borders(c, id, frame)
    })
}

mod borders;
mod linear;

/// The evaluation work the polygons between the borders of one region may
/// take. The cells of [`tiles`] are what is left for a dearer region.
const FILL_WORK: u64 = 1_000_000;

#[derive(Default)]
pub struct Drawing {
    /// Convex polygons in screen coordinates. Their interiors are disjoint.
    pub fill: Vec<super::Path>,
    /// Border paths paired with whether the inequality is strict.
    pub borders: Vec<(super::Path, bool)>,
}

// Select the other cells without changing the boundary or the function.
// An undefined sample is neither true nor false and must stay unpainted.
fn fill_value(c: &Construction, id: Id) -> f64 {
    let appearance = c.appearance(id);
    let inverse = appearance
        .fill
        .as_ref()
        .and_then(|f| f.inverse)
        .or_else(|| appearance.saved_fill.as_ref()?.style.as_ref()?.inverse)
        .unwrap_or(false);
    if inverse {
        0.0
    } else {
        1.0
    }
}

// DrawInequality.updateRecursive takes the area of a single implicit
// comparison directly from BernsteinCurveFiller.evaluateFilled. A Boolean
// combination still complements its final shape, never individual leaves.
fn plane_fill_value(c: &Construction, id: Id, implicit_root: impl FnOnce() -> bool) -> f64 {
    let target = fill_value(c, id);
    if target == 0.0 && implicit_root() {
        1.0
    } else {
        target
    }
}

pub fn draw(c: &Construction, id: Id, frame: &Frame) -> Drawing {
    if !frame.resolves() {
        return Drawing::default();
    }
    if c.is_plane_inequality(id) {
        if !c.draws_inequality(id) {
            return Drawing::default();
        }
        let deadline = crate::expr::work_done().saturating_add(FILL_WORK);
        return crate::expr::with_work_deadline(deadline, || {
            linear::draw(c, id, frame).or_else(|| borders::draw(c, id, frame))
        })
        .unwrap_or_else(|| tiled(c, id, frame));
    }
    tiled(c, id, frame)
}

fn tiled(c: &Construction, id: Id, frame: &Frame) -> Drawing {
    Drawing {
        fill: tiles(c, id, frame)
            .into_iter()
            .map(|[a, b, x, y]| vec![(a, b), (x, b), (x, y), (a, y)])
            .collect(),
        borders: Vec::new(),
    }
}

/// Screen rectangles covering the positive cells, with consecutive cells
/// in a row combined in one rectangle. Numeric functions define no region.
pub fn tiles(c: &Construction, id: Id, frame: &Frame) -> Vec<[f64; 4]> {
    // asked first: its work is no part of the allowance of the cells
    let shown = c.line_inequality(id).is_some() || c.draws_inequality(id);
    let deadline = crate::expr::work_done().saturating_add(crate::plot::DRAW_DEADLINE);
    crate::expr::with_work_deadline(deadline, || {
        let mut tiles = Vec::new();
        if !frame.resolves() {
            return tiles;
        }
        if let Some(of_y) = c.line_inequality(id) {
            return bands(c, id, of_y, frame);
        }
        if !shown {
            return tiles;
        }
        let mut columns = ((frame.width() / 10.0).ceil() as usize).clamp(8, 64);
        let mut rows = ((frame.height() / 10.0).ceil() as usize).clamp(8, 64);
        let work = crate::expr::IntersectionWork::new();
        // Five probes price a sample; a region too dear for the allowance at
        // ten pixels a cell is sampled with larger cells instead of not at all.
        let start = crate::expr::work_done();
        let target = plane_fill_value(c, id, || {
            crate::expr::inequality::implicit_root(c, id, &work)
        });
        let mut price = 1;
        for (fx, fy) in [(0.5, 0.5), (0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)] {
            let before = crate::expr::work_done();
            let (wx, wy) = frame.screen_to_world(fx * frame.width(), fy * frame.height());
            let _ = work.sample_system(c, id, wx, &[wy]);
            price = price.max(crate::expr::work_done() - before);
        }
        let left = crate::plot::DRAW_DEADLINE.saturating_sub(crate::expr::work_done() - start);
        let cells = left * 3 / 4 / price;
        while (columns * rows) as u64 > cells && (columns > 8 || rows > 8) {
            columns = (columns * 7 / 8).max(8);
            rows = (rows * 7 / 8).max(8);
        }
        let (dx, dy) = (frame.width() / columns as f64, frame.height() / rows as f64);
        for row in 0..rows {
            let y = row as f64 * dy;
            let mut start = None;
            for column in 0..=columns {
                let x = column as f64 * dx;
                let inside = column < columns && {
                    let (wx, wy) = frame.screen_to_world(x + dx / 2.0, y + dy / 2.0);
                    work.sample_system(c, id, wx, &[wy]) == target
                };
                if inside {
                    start.get_or_insert(x);
                } else if let Some(start) = start.take() {
                    tiles.push([start, y, x, y + dy]);
                }
            }
            if work.exhausted() {
                // The probes saw a cheaper sample than part of the grid
                // costs: keep the rows sampled inside the allowance.
                break;
            }
        }
        tiles
    })
}

/// The parts of an inequality displayed on the x-axis, in screen coordinates.
#[derive(Default)]
pub struct Axis {
    /// Each run has an inset at a finite endpoint, where its marker goes.
    pub runs: Vec<[(f64, bool); 2]>,
    /// The Boolean records whether the boundary point belongs to the region.
    pub endpoints: Vec<(f64, bool)>,
}

/// The intervals and endpoints along a one-variable inequality's axis.
pub fn axis(c: &Construction, id: Id, frame: &Frame) -> Axis {
    let deadline = crate::expr::work_done().saturating_add(super::DRAW_DEADLINE);
    crate::expr::with_work_deadline(deadline, || {
        let mut axis = Axis::default();
        if !frame.resolves() {
            return axis;
        }
        let Some(borders) = c.inequality_borders(id) else {
            return axis;
        };
        let of_y = c.line_inequality(id) == Some(true);
        let (lo, hi) = if of_y {
            (
                frame.screen_to_world(0.0, frame.height() + 16.0).1,
                frame.screen_to_world(0.0, -16.0).1,
            )
        } else {
            (
                frame.screen_to_world(-16.0, 0.0).0,
                frame.screen_to_world(frame.width() + 16.0, 0.0).0,
            )
        };
        let holds = |x| c.function_value(id, x) == Some(1.0);
        let screen = |at| {
            if of_y {
                frame.world_to_screen(0.0, at).1
            } else {
                frame.world_to_screen(at, 0.0).0
            }
        };
        let mut cuts = vec![lo];
        cuts.extend(borders.into_iter().filter(|&x| x > lo && x < hi));
        cuts.push(hi);

        let mut left = cuts[0];
        let mut left_is_endpoint = false;
        let mut before = holds(left.midpoint(cuts[1]));
        for window in cuts[1..].windows(2) {
            let at = window[0];
            let after = holds(at.midpoint(window[1]));
            let closed = holds(at);
            if before != after || before != closed {
                if before {
                    axis.runs
                        .push([(screen(left), left_is_endpoint), (screen(at), true)]);
                }
                axis.endpoints.push((screen(at), closed));
                left = at;
                left_is_endpoint = true;
            }
            before = after;
        }
        if before {
            axis.runs
                .push([(screen(left), left_is_endpoint), (screen(hi), false)]);
        }
        if crate::expr::work_done() > deadline {
            return Axis::default();
        }
        axis
    })
}

/// The region of a Boolean function of one variable: a band across the
/// view between two neighbouring borders wherever the function holds
/// between them (`DrawInequality1Var`, `Inequality.getZeros`).
fn bands(c: &Construction, id: Id, of_y: bool, frame: &Frame) -> Vec<[f64; 4]> {
    let Some(borders) = c.inequality_borders(id) else {
        return Vec::new();
    };
    let (w, h) = (frame.width(), frame.height());
    // The view's extent along the variable, in world coordinates.
    let (lo, hi) = if of_y {
        let (_, top) = frame.screen_to_world(0.0, 0.0);
        let (_, bottom) = frame.screen_to_world(0.0, h);
        (bottom, top)
    } else {
        let (left, _) = frame.screen_to_world(0.0, 0.0);
        let (right, _) = frame.screen_to_world(w, 0.0);
        (left, right)
    };
    let mut cuts = vec![lo];
    cuts.extend(borders.into_iter().filter(|&z| z > lo && z < hi));
    cuts.push(hi);
    let to_screen = |v: f64| {
        if of_y {
            frame.world_to_screen(0.0, v).1
        } else {
            frame.world_to_screen(v, 0.0).0
        }
    };
    let mut bands: Vec<[f64; 4]> = Vec::new();
    let target = fill_value(c, id);
    for pair in cuts.windows(2) {
        if c.function_value(id, 0.5 * (pair[0] + pair[1])) != Some(target) {
            continue;
        }
        let (a, b) = (to_screen(pair[0]), to_screen(pair[1]));
        let (a, b) = (a.min(b), a.max(b));
        // Neighbouring bands join, as in one filled area.
        let joined = bands.last_mut().filter(|band| {
            let end = if of_y { band[1] } else { band[2] };
            (end - if of_y { b } else { a }).abs() < 1e-9
        });
        match joined {
            Some(band) if of_y => band[1] = a,
            Some(band) => band[2] = b,
            None if of_y => bands.push([0.0, a, w, b]),
            None => bands.push([a, 0.0, b, h]),
        }
    }
    bands
}

#[cfg(test)]
#[test]
fn canvas_remaining_drawings_share_one_expression_budget_per_plot() {
    use std::fmt::Write as _;
    let mut script = String::from("f0(x) = x\n");
    for i in 1..100 {
        writeln!(script, "f{i}(x) = f{}(x) + 1", i - 1).unwrap();
    }
    script.push_str("region(x,y) = f99(x) > y\ncurve = Curve(t, f99(t), t, -3, 3)");
    let c = crate::script::load(&script).unwrap();
    let frame = Frame::fit(crate::svg::View::fit(&c), 1000.0, 800.0);
    let start = crate::expr::work_done();
    let _ = tiles(&c, c.id("region").unwrap(), &frame);
    assert!(crate::expr::work_done() - start <= crate::plot::MAX_DRAW_WORK);
    let start = crate::expr::work_done();
    let _ = crate::algo::curve::plot(&c, c.id("curve").unwrap(), &frame);
    assert!(crate::expr::work_done() - start <= crate::plot::MAX_DRAW_WORK);
}
