// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/plot/interval/IntervalPath.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/plot/interval/JoinLines.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The interval path used by supported single-occurrence functions.

use super::function::Plot;
use super::{Cutter, Frame, DRAW_DEADLINE};
use crate::expr::{self, Bin, Entry, Node, Un};
use crate::{Construction, Id};

mod arithmetic;
use arithmetic::{Range, Set};

type Sample = Box<dyn Fn(Range) -> Set>;
const MAX_INTERVAL_NODES: usize = 128;

pub(super) fn plot(c: &Construction, id: Id, frame: &Frame) -> Option<Plot> {
    let source = expr::copied_object(c, id).unwrap_or(id);
    if !frame.resolves() || expr::function_interval(c, source).is_some() {
        return None;
    }
    let entry = expr::function_object_entry(c, id)?;
    let mut visits = MAX_INTERVAL_NODES;
    let sample = compile(c, entry, entry.root, &mut visits, &mut false)?;
    let cost = (MAX_INTERVAL_NODES - visits) as u64;
    let columns = (frame.width().ceil() as usize).clamp(1, 4096);
    let view = frame.visible(0.0);
    let step = (view.xmax - view.xmin) / columns as f64;
    let deadline = expr::work_done().saturating_add(DRAW_DEADLINE);
    let at = |i: usize| view.xmin + step * i as f64;
    let mut samples = (0..columns)
        .map(|i| expr::charge_carrier_units(deadline, cost).then(|| sample([at(i), at(i + 1)])));
    let mut cutter = Cutter::new(frame);
    let mut left = Set::Empty;
    let mut current = samples.next()??;
    let mut previous = None;
    let mut label = None;
    for i in 0..columns {
        let right = samples.next().unwrap_or(Some(Set::Empty))?;
        let (x0, x1) = (at(i), at(i + 1));
        let joined = previous.is_some();
        let label_y = match current {
            Set::Empty | Set::Overflow => {
                previous = None;
                None
            }
            Set::Whole => {
                segment(&mut cutter, (x0, view.ymin), (x0, view.ymax));
                previous = None;
                joined.then_some((0.0, 0.0))
            }
            Set::Inverted([lo, hi]) => {
                draw_inverted(
                    &mut cutter,
                    frame,
                    [at(i), at(i + 1), at(i + 2)],
                    [lo, hi],
                    left,
                    right,
                    i + 1 < columns,
                );
                if !matches!(right, Set::Inverted(_)) {
                    previous = None;
                }
                joined.then_some((x0, lo))
            }
            Set::Connected([lo, hi]) if lo == hi && lo.is_infinite() => {
                previous = None;
                None
            }
            Set::Connected([lo, hi]) => {
                if let Some(old_lo) = previous {
                    if hi.is_infinite() || lo.is_infinite() {
                        let (y, edge) = if hi.is_infinite() {
                            (lo, view.ymax)
                        } else {
                            (hi, view.ymin)
                        };
                        previous = (view.ymin..=view.ymax).contains(&y).then(|| {
                            segment(&mut cutter, (x0, y), (x0.midpoint(x1), edge));
                            edge
                        });
                    } else if lo < old_lo {
                        cutter.line_to((x0, hi));
                        cutter.line_to((x1, lo));
                        previous = Some(lo);
                    } else {
                        cutter.line_to((x0, lo));
                        cutter.line_to((x1, hi));
                        previous = Some(lo);
                    }
                } else {
                    let top = if hi.is_finite() { hi } else { view.ymax };
                    let bottom = if lo.is_finite() { lo } else { view.ymin };
                    // The initial interval is drawn at the right edge of its column.
                    if lo.is_finite() && hi.is_finite() || top > bottom {
                        segment(&mut cutter, (x1, top), (x1, bottom));
                        previous = Some(lo);
                    }
                }
                joined.then_some((x0, lo))
            }
        };
        if let (None, Some((x, y))) = (label, label_y) {
            if current == Set::Whole || (view.ymin..view.ymax).contains(&y) {
                let (x, y) = frame.world_to_screen(x, y);
                label = Some((x.trunc(), y.trunc()));
            }
        }
        left = current;
        current = right;
    }
    let mut paths = cutter.finish();
    for path in &mut paths {
        simplify(path);
    }
    Some(Plot { paths, label })
}

/// Condense runs of subpixel chords before stroking them on the canvas.
fn simplify(path: &mut super::Path) {
    const LOOKAHEAD: usize = 16;
    const MAX_ERROR: f64 = 0.1;
    let mut write = 1;
    let mut start = 0;
    while start + 1 < path.len() {
        let a = path[start];
        let limit = (start + LOOKAHEAD).min(path.len() - 1);
        let end = (start + 2..=limit)
            .find(|&end| {
                let b = path[end];
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let length = dx.hypot(dy);
                path[start + 1..end].iter().any(|&(x, y)| {
                    let (x, y) = (x - a.0, y - a.1);
                    if length == 0.0 {
                        return x.hypot(y) > MAX_ERROR;
                    }
                    let along = x * dx + y * dy;
                    along < 0.0
                        || along > length * length
                        || (x * dy - y * dx).abs() > MAX_ERROR * length
                })
            })
            .map_or(limit, |end| end - 1);
        path[write] = path[end];
        write += 1;
        start = end;
    }
    path.truncate(write);
}

fn segment(cutter: &mut Cutter<'_>, a: (f64, f64), b: (f64, f64)) {
    cutter.move_to(a);
    cutter.line_to(b);
}

fn draw_inverted(
    cutter: &mut Cutter<'_>,
    frame: &Frame,
    x: [f64; 3],
    [lo, hi]: Range,
    left: Set,
    right: Set,
    has_next: bool,
) {
    let [x0, x1, x2] = x;
    let view = frame.visible(0.0);
    let (bottom, top) = (view.ymin, view.ymax);
    if !has_next || matches!(right, Set::Inverted(_)) {
        if hi > bottom {
            segment(cutter, (x0, bottom), (x1, lo));
        }
        if lo < top {
            segment(cutter, (x1, top), (x1, hi));
        }
        return;
    }
    let bounds = |s| match s {
        Set::Connected(b) | Set::Inverted(b) => Some(b),
        Set::Whole => Some([f64::NEG_INFINITY, f64::INFINITY]),
        _ => None,
    };
    let infinite = |s| {
        matches!(s, Set::Whole)
            || matches!(s, Set::Connected([a, b]) if a.is_infinite() || b.is_infinite())
    };
    let left_bounds = bounds(left);
    let right_bounds = bounds(right);
    if hi < 1e15 && !infinite(left) {
        let diff = |b: Option<Range>| b.map_or(f64::INFINITY, |b| (hi - b[1]).abs());
        let dl = diff(left_bounds);
        let dr = diff(right_bounds);
        if dl <= 1e-12 {
            let y = left_bounds.unwrap()[1];
            if y <= top + 5.0 {
                segment(cutter, (x0, y), (x0, top));
            }
        } else if dr <= 1e-12 {
            let y = right_bounds.unwrap()[1];
            if y <= top + 5.0 {
                segment(cutter, (x2, y), (x1, top));
            }
        } else if hi < top {
            let end = if dl < dr { x0 } else { x2 };
            segment(cutter, (x2, top), (end, hi));
        }
    }
    if lo > -1e15 {
        let diff =
            |b: Option<Range>| b.map_or(-1.0, |b| frame.world_to_screen(0.0, (lo - b[0]).abs()).1);
        let dl = diff(left_bounds);
        let dr = diff(right_bounds);
        if infinite(right) {
            let y = left_bounds.map_or(lo, |b| b[0]);
            segment(cutter, (x0, y), (x0, bottom));
        } else if dl.abs() <= 1e-8 {
            segment(cutter, (x0, lo), (x0, bottom));
        } else if dr.abs() <= 1e-8 || (dl < dr && lo >= bottom - 5.0) {
            segment(cutter, (x2, lo), (x1, bottom));
        } else if lo >= bottom - 5.0 {
            segment(cutter, (x0, lo), (x1, bottom));
        }
    }
}

fn compile(
    c: &Construction,
    e: &Entry,
    i: u32,
    visits: &mut usize,
    seen_variable: &mut bool,
) -> Option<Sample> {
    *visits = visits.checked_sub(1)?;
    let constant = |n: f64| -> Option<Sample> {
        n.is_finite()
            .then(|| Box::new(move |_| Set::connected(n, n)) as Sample)
    };
    match e.nodes[i as usize] {
        Node::Num(n) | Node::AngleLiteral(n) => constant(n),
        Node::MinusOne => constant(-1.0),
        Node::Degree => constant(std::f64::consts::PI / 180.0),
        Node::Obj(id) => constant(c.number(id)?),
        Node::Var if !*seen_variable => {
            *seen_variable = true;
            Some(Box::new(Set::Connected))
        }
        Node::Un(op, a)
            if matches!(
                op,
                Un::Abs
                    | Un::Sqrt
                    | Un::Cbrt
                    | Un::Exp
                    | Un::Ln
                    | Un::Log10
                    | Un::Log2
                    | Un::Sin
                    | Un::Cos
                    | Un::Tan
                    | Un::Cot
                    | Un::Sec
                    | Un::Csc
                    | Un::Asin
                    | Un::Acos
                    | Un::Atan
                    | Un::Sinh
                    | Un::Cosh
                    | Un::Tanh
            ) =>
        {
            let operand = compile(c, e, a, visits, seen_variable)?;
            Some(Box::new(move |x| operand(x).unary(op)))
        }
        Node::Bin(
            op @ (Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow | Bin::RootPow | Bin::LogB),
            a,
            b,
        ) => {
            let left = compile(c, e, a, visits, seen_variable)?;
            if matches!(op, Bin::Pow | Bin::RootPow) {
                let mut exponent_has_variable = false;
                let right = compile(c, e, b, visits, &mut exponent_has_variable)?;
                let Set::Connected([a, b]) = right([0.0, 1.0]) else {
                    return None;
                };
                if exponent_has_variable || a != b || !a.is_finite() {
                    return None;
                }
                let n = (1.0 / a).round();
                let signed = op == Bin::RootPow && n.is_finite() && n % 2.0 != 0.0;
                return Some(Box::new(move |x| left(x).power(a, signed)));
            }
            let right = compile(c, e, b, visits, seen_variable)?;
            Some(Box::new(move |x| left(x).binary(op, right(x))))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg::View;

    fn draw(expression: &str, width: f64) -> Plot {
        let c = crate::script::load(&format!("f(x) = {expression}")).unwrap();
        let frame = Frame::fit(
            View {
                xmin: -1.0,
                xmax: 1.0,
                ymin: -1.0,
                ymax: 1.0,
            },
            width,
            width,
        );
        plot(&c, c.id("f").unwrap(), &frame).unwrap()
    }

    #[test]
    fn interval_plot_keeps_an_extremum_inside_a_pixel() {
        assert!(draw("(x - 0.125)^2", 4.0)
            .paths
            .iter()
            .flatten()
            .any(|&(_, y)| y == 2.0));
    }

    #[test]
    fn intervals_with_a_pole_do_not_join_its_two_rays() {
        let graph = draw("1 / (x - 0.1)", 120.0);
        assert!(graph.paths.len() >= 2);
        assert!(graph
            .paths
            .iter()
            .all(|path| path.iter().all(|p| p.1 <= 60.0) || path.iter().all(|p| p.1 >= 60.0)));
    }

    #[test]
    fn an_unbounded_logarithm_interval_reaches_the_lower_edge() {
        let graph = draw("ln(x - 0.12) + 1.5", 9.0);
        assert!(graph
            .paths
            .iter()
            .flatten()
            .any(|&(x, y)| x > 5.0 && y >= 9.0));
    }

    #[test]
    fn empty_intervals_end_the_run_and_partial_domains_keep_the_boundary() {
        let graph = draw("sqrt(x - 0.13)", 20.0);
        let points = graph.paths.iter().flatten();
        assert!(points.clone().all(|&(x, _)| x >= 11.0));
        assert!(points.clone().any(|&(_, y)| y == 10.0));
    }
}
