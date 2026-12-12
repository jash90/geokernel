// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/AdaptiveQuadTree.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/QuadTree.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/ImplicitCurveMarchingRect.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/QuadTreeEdgeConfig.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/QuadTreeRectConfigProvider.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/MarchingConfigProvider.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/ContourAssembler.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/SimpleContourLinker.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/PointList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/implicit/GeoImplicitCurve.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The path of an implicit curve (`GeoImplicitCurve.getLocus`): the
//! adaptive quadtree that traces each factor over the view into locus
//! points, and `polishPointOnPath`, which moves a point projected onto
//! those points back onto the curve.

use crate::kernel::locus::LocusPoint;
use std::collections::VecDeque;

/// The function whose zero set is the curve.
pub(crate) trait Surface {
    /// The number of factors traced one after the other.
    fn factors(&self) -> usize;
    /// `evaluateImplicitCurve(x, y, factor)`.
    fn factor(&self, k: usize, x: f64, y: f64) -> f64;
    /// `evaluateImplicitCurve(x, y)`.
    fn value(&self, x: f64, y: f64) -> f64;
    /// `derivativeX` and `derivativeY`.
    fn gradient(&self, x: f64, y: f64) -> (f64, f64);
}

/// A polynomial curve: the coefficients of the whole polynomial and of
/// each factor, indexed by the power of x, then of y.
pub(crate) struct Polynomial<'a> {
    pub(crate) full: &'a [Vec<f64>],
    pub(crate) factors: Vec<&'a [Vec<f64>]>,
}

impl Surface for Polynomial<'_> {
    fn factors(&self) -> usize {
        self.factors.len()
    }

    fn factor(&self, k: usize, x: f64, y: f64) -> f64 {
        eval_poly(x, y, self.factors[k])
    }

    fn value(&self, x: f64, y: f64) -> f64 {
        eval_poly(x, y, self.full)
    }

    fn gradient(&self, x: f64, y: f64) -> (f64, f64) {
        (eval_diff_x(x, y, self.full), eval_diff_y(x, y, self.full))
    }
}

/// `GeoImplicitCurve.evalPolyCoeffAt`: Horner in x of Horner in y.
pub(crate) fn eval_poly(x: f64, y: f64, coeff: &[Vec<f64>]) -> f64 {
    let mut sum = 0.0;
    for row in coeff.iter().rev() {
        let mut zs = 0.0;
        for &c in row.iter().rev() {
            zs = y * zs + c;
        }
        sum = sum * x + zs;
    }
    sum
}

/// `GeoImplicitCurve.evalDiffXPolyAt`.
fn eval_diff_x(x: f64, y: f64, coeff: &[Vec<f64>]) -> f64 {
    let mut sum = 0.0;
    for i in (1..coeff.len()).rev() {
        let mut zs = 0.0;
        for &c in coeff[i].iter().rev() {
            zs = y * zs + c;
        }
        sum = sum * x + i as f64 * zs;
    }
    sum
}

/// `GeoImplicitCurve.evalDiffYPolyAt`.
fn eval_diff_y(x: f64, y: f64, coeff: &[Vec<f64>]) -> f64 {
    let mut sum = 0.0;
    for row in coeff.iter().rev() {
        let mut zs = 0.0;
        for j in (1..row.len()).rev() {
            zs = y * zs + j as f64 * row[j];
        }
        sum = sum * x + zs;
    }
    sum
}

/// `AdaptiveQuadTree.RES_COARSE` and `MAX_SPLIT`.
const RES_COARSE: f64 = 8.0;
const MAX_SPLIT: usize = 40;
/// `GeoImplicitCurve.MASK`.
const MASK: [u32; 4] = [0x9, 0xC, 0x6, 0x3];
/// The flags of `QuadTreeEdgeConfig`: `EMPTY` and `T0101`.
const EMPTY: i32 = 0;
const T0101: i32 = 5;
const VALID: i32 = 10;
const T_INV: i32 = -1;
/// The depth of `plot` (`refineOnHighWorkload` when the grid took at most
/// `fastDrawThreshold` milliseconds, as it does for the curves a user
/// types).
const PLOT_DEPTH: u32 = 3;
const SEGMENT_CHECK_DEPTH: u32 = 2;
const LIST_THRESHOLD: usize = 48;
/// A saddle (`T0101`) splits its rectangle again; past this depth the
/// rectangle is dropped, so that a degenerate curve cannot recurse forever.
const MAX_DEPTH: u32 = 48;

/// The evaluations one trace may make.
pub(crate) const TRACE_WORK: u64 = 4_000_000;

#[derive(Clone, Copy)]
struct Rect {
    evals: [f64; 4],
    x: usize,
    y: usize,
    shares: u32,
    status: i32,
    fx: f64,
    fy: f64,
    singular: bool,
    x1: f64,
    y1: f64,
}

impl Rect {
    fn x2(&self) -> f64 {
        self.x1 + self.fx
    }

    fn y2(&self) -> f64 {
        self.y1 + self.fy
    }

    fn top_left(&self) -> f64 {
        self.evals[0]
    }

    fn top_right(&self) -> f64 {
        self.evals[1]
    }

    fn bottom_right(&self) -> f64 {
        self.evals[2]
    }

    fn bottom_left(&self) -> f64 {
        self.evals[3]
    }
}

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    line_to: bool,
}

impl Pt {
    fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            line_to: false,
        }
    }
}

/// `PointList`.
struct PointList {
    start: Pt,
    end: Pt,
    pts: VecDeque<Pt>,
}

impl PointList {
    fn new(mut start: Pt, mut end: Pt) -> Self {
        start.line_to = false;
        end.line_to = true;
        Self {
            start,
            end,
            pts: VecDeque::new(),
        }
    }

    /// `mergeTo` of another list. As in the reference, when this list is
    /// the shorter one the start of `pl` is not carried over.
    fn merge_to(&mut self, mut pl: PointList) {
        self.pts.push_back(self.end);
        let mut pl_start = pl.start;
        pl_start.line_to = true;
        self.pts.push_back(pl_start);
        self.end = pl.end;
        let (s1, s2) = (self.pts.len(), pl.pts.len());
        if s2 == 0 {
            return;
        }
        if s1 < s2 {
            // `listIterator(s1 - 1)` walked backwards: every element but
            // the last
            for i in (0..s1 - 1).rev() {
                pl.pts.push_front(self.pts[i]);
            }
            self.pts = pl.pts;
        } else {
            self.pts.extend(pl.pts);
        }
    }

    /// `mergeTo(this)`: the list closes on itself.
    fn close(&mut self) {
        self.pts.push_back(self.end);
        let mut start = self.start;
        start.line_to = true;
        self.pts.push_back(start);
    }

    fn extend_back(&mut self, mut p: Pt) {
        p.line_to = false;
        let mut start = self.start;
        start.line_to = true;
        self.pts.push_front(start);
        self.start = p;
    }

    fn extend_front(&mut self, mut p: Pt) {
        p.line_to = true;
        self.pts.push_back(self.end);
        self.end = p;
    }
}

/// `SimpleContourLinker` with its `ContourAssembler`.
struct Linker {
    lists: VecDeque<PointList>,
    threshold: usize,
    output: Vec<LocusPoint>,
}

fn equal(a: Pt, b: Pt) -> bool {
    // `DoubleUtil.isEqual(a, b, 1e-10)`
    (a.x - b.x).abs() <= 1e-10 && (a.y - b.y).abs() <= 1e-10
}

impl Linker {
    fn link(&mut self, p0: Pt, p1: Pt) {
        // `canChangePointOrder`
        let (p0, p1) = if p0.x > p1.x { (p1, p0) } else { (p0, p1) };
        let first = self.lists.iter().position(|l| equal(p1, l.start));
        let second = self.lists.iter().position(|l| equal(p0, l.end));
        match (first, second) {
            (Some(i), Some(j)) if i == j => {
                // `itr1.remove()` takes the list away before it is merged
                // with itself, so the closed list is never flushed
                let mut list = self.lists.remove(i).expect("listed");
                list.close();
            }
            (Some(i), Some(j)) => {
                let points1 = self.lists.remove(i).expect("listed");
                let j = if j > i { j - 1 } else { j };
                self.lists[j].merge_to(points1);
            }
            (Some(i), None) => self.lists[i].extend_back(p0),
            (None, Some(j)) => self.lists[j].extend_front(p1),
            (None, None) => self.lists.push_front(PointList::new(p0, p1)),
        }
        if self.lists.len() > self.threshold {
            self.flush();
        }
    }

    fn flush(&mut self) {
        let point = |p: Pt| LocusPoint {
            x: p.x,
            y: p.y,
            line_to: p.line_to,
        };
        for list in self.lists.drain(..) {
            self.output.push(point(list.start));
            self.output.extend(list.pts.into_iter().map(point));
            self.output.push(point(list.end));
        }
    }
}

/// `GeoImplicitCurve.interpolate(fa, fb, p1, p2)`.
fn interpolate(fa: f64, fb: f64, p1: f64, p2: f64) -> f64 {
    let r = -fb / (fa - fb);
    if (0.0..=1.0).contains(&r) {
        r * (p1 - p2) + p2
    } else {
        (p1 + p2) * 0.5
    }
}

fn min_abs(a: f64, b: f64) -> f64 {
    a.abs().min(b.abs())
}

/// `QuadTreeEdgeConfig.getPoints`, `getQ1` and `getQ2` of the flags 1 to 7
/// but 5.
fn edge_points(flag: i32, r: &Rect) -> Option<([Pt; 2], f64, f64)> {
    let (tl, tr, br, bl) = (
        r.top_left(),
        r.top_right(),
        r.bottom_right(),
        r.bottom_left(),
    );
    let (x1, x2, y1, y2) = (r.x1, r.x2(), r.y1, r.y2());
    Some(match flag {
        1 => (
            [
                Pt::new(x1, interpolate(bl, tl, y2, y1)),
                Pt::new(interpolate(bl, br, x1, x2), y2),
            ],
            min_abs(bl, tl),
            min_abs(bl, br),
        ),
        2 => (
            [
                Pt::new(x2, interpolate(br, tr, y2, y1)),
                Pt::new(interpolate(br, bl, x2, x1), y2),
            ],
            min_abs(br, tr),
            min_abs(br, bl),
        ),
        3 => (
            [
                Pt::new(x1, interpolate(tl, bl, y1, y2)),
                Pt::new(x2, interpolate(tr, br, y1, y2)),
            ],
            min_abs(tl, bl),
            min_abs(tr, br),
        ),
        4 => (
            [
                Pt::new(x2, interpolate(tr, br, y1, y2)),
                Pt::new(interpolate(tr, tl, x2, x1), y1),
            ],
            min_abs(tr, br),
            min_abs(tr, tl),
        ),
        6 => (
            [
                Pt::new(interpolate(tl, tr, x1, x2), y1),
                Pt::new(interpolate(bl, br, x1, x2), y2),
            ],
            min_abs(tl, tr),
            min_abs(bl, br),
        ),
        7 => (
            [
                Pt::new(x1, interpolate(tl, bl, y1, y2)),
                Pt::new(interpolate(tl, tr, x1, x2), y1),
            ],
            min_abs(bl, tl),
            min_abs(tl, tr),
        ),
        _ => return None,
    })
}

/// `QuadTree.edgeConfig`.
fn edge_config(r: &Rect) -> i32 {
    let cut = |a: f64, b: f64| i32::from(a * b <= 0.0);
    let config = (cut(r.evals[0], r.evals[1]) << 3)
        | (cut(r.evals[1], r.evals[2]) << 2)
        | (cut(r.evals[2], r.evals[3]) << 1)
        | cut(r.evals[3], r.evals[0]);
    if config == 15 || config == 0 {
        EMPTY
    } else {
        config
    }
}

/// `MarchingConfigProvider.configure` with the fold of
/// `QuadTreeRectConfigProvider.configure`.
fn configure(r: &Rect) -> i32 {
    let mut config: i32 = 0;
    for &v in &r.evals {
        let sign = if v.is_infinite() || v.is_nan() {
            -1
        } else {
            i32::from(v > 0.0)
        };
        config = (config << 1) | sign;
    }
    if config >= 8 {
        !config & 0xf
    } else {
        config
    }
}

struct Tree<'s, S: Surface> {
    surface: &'s S,
    factor: usize,
    grid: Vec<Vec<Rect>>,
    sw: usize,
    sh: usize,
    linker: Linker,
    work: u64,
}

impl<S: Surface> Tree<'_, S> {
    fn eval(&mut self, x: f64, y: f64) -> Option<f64> {
        self.work = self.work.checked_sub(1)?;
        Some(self.surface.factor(self.factor, x, y))
    }

    /// `ImplicitCurveMarchingRect.split`.
    fn split(&mut self, r: &Rect) -> Option<[Rect; 4]> {
        let (fx2, fy2) = (r.fx * 0.5, r.fy * 0.5);
        let (x1, y1) = (r.x1, r.y1);
        let mut rect = [0, 1, 2, 3].map(|i| {
            let mut n = Rect {
                evals: [0.0; 4],
                x: r.x,
                y: r.y,
                shares: r.shares & MASK[i],
                status: 0,
                fx: fx2,
                fy: fy2,
                singular: r.singular,
                x1,
                y1,
            };
            n.evals[i] = r.evals[i];
            n
        });
        rect[1].x1 += fx2;
        rect[2].x1 += fx2;
        rect[2].y1 += fy2;
        rect[3].y1 += fy2;
        rect[1].evals[0] = self.eval(rect[1].x1, rect[1].y1)?;
        rect[2].evals[0] = self.eval(rect[2].x1, rect[2].y1)?;
        rect[2].evals[1] = self.eval(x1 + r.fx, y1 + fy2)?;
        rect[2].evals[3] = self.eval(x1 + fx2, y1 + r.fy)?;
        rect[3].evals[0] = self.eval(rect[3].x1, rect[3].y1)?;
        let middle = rect[2].evals[0];
        rect[3].evals[1] = middle;
        rect[0].evals[2] = middle;
        rect[1].evals[3] = middle;
        rect[0].evals[1] = rect[1].evals[0];
        rect[0].evals[3] = rect[3].evals[0];
        rect[1].evals[2] = rect[2].evals[1];
        rect[3].evals[2] = rect[2].evals[3];
        Some(rect)
    }

    fn create_tree(&mut self, r: &Rect, depth: u32) -> Option<()> {
        if depth > MAX_DEPTH {
            return Some(());
        }
        let n = self.split(r)?;
        for rect in &n {
            self.plot(rect, depth)?;
        }
        Some(())
    }

    /// `ContourAssembler.add` with a `QuadTreeRectConfigProvider`.
    fn add(&mut self, r: &Rect) -> Option<i32> {
        let flag = configure(r);
        let flag = if (1..=7).contains(&flag) || flag == 0 {
            flag
        } else {
            T_INV
        };
        if flag == T0101 || flag == T_INV {
            return Some(flag);
        }
        let Some((pts, q1, q2)) = edge_points(flag, r) else {
            return Some(EMPTY);
        };
        // `checkContinuity`
        let l0 = self.eval(pts[0].x, pts[0].y)?.abs();
        let l1 = self.eval(pts[1].x, pts[1].y)?.abs();
        if !(l0 <= q1 && l1 <= q2) {
            return Some(EMPTY);
        }
        self.linker.link(pts[0], pts[1]);
        Some(VALID)
    }

    fn plot(&mut self, r: &Rect, depth: u32) -> Option<()> {
        if depth < SEGMENT_CHECK_DEPTH {
            return self.create_tree(r, depth + 1);
        }
        let e = edge_config(r);
        if self.grid[r.y][r.x].singular || e != EMPTY {
            if depth >= PLOT_DEPTH {
                if self.add(r)? == T0101 {
                    return self.create_tree(r, depth + 1);
                }
                let shared = e as u32 & r.shares;
                if r.x != 0 && shared & 0x1 != 0 {
                    self.nonempty(r.y, r.x - 1);
                }
                if r.x + 1 != self.sw && shared & 0x4 != 0 {
                    self.nonempty(r.y, r.x + 1);
                }
                if r.y != 0 && shared & 0x8 != 0 {
                    self.nonempty(r.y - 1, r.x);
                }
                if r.y + 1 != self.sh && shared & 0x2 != 0 {
                    self.nonempty(r.y + 1, r.x);
                }
            } else {
                return self.create_tree(r, depth + 1);
            }
        }
        Some(())
    }

    fn nonempty(&mut self, ry: usize, rx: usize) {
        if self.grid[ry][rx].status == EMPTY {
            self.grid[ry][rx].status = 1;
        }
    }
}

/// The window of a trace: `GeoImplicitCurve.updatePathQuadTree` of the view
/// bounds `[xmin, xmax, ymin, ymax, xscale, yscale]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Window {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale_x: f64,
    scale_y: f64,
}

impl Window {
    pub(crate) fn new(view: [f64; 6]) -> Self {
        let [xmin, xmax, ymin, ymax, scale_x, scale_y] = view;
        let (w, h) = (xmax - xmin, ymax - ymin);
        Self {
            x: xmin,
            // `quadTree.updatePath(x, y - h, ...)` with `y = ymax`
            y: ymax - h,
            w,
            h,
            scale_x,
            scale_y,
        }
    }
}

/// `AdaptiveQuadTree.updatePath`: the locus points of every factor, or
/// `None` when the trace runs out of work.
pub(crate) fn trace(surface: &impl Surface, window: Window) -> Option<Vec<LocusPoint>> {
    let Window {
        x,
        y,
        w,
        h,
        scale_x,
        scale_y,
    } = window;
    let mut linker = Linker {
        lists: VecDeque::new(),
        threshold: LIST_THRESHOLD,
        output: Vec::new(),
    };
    let mut work = TRACE_WORK;
    for factor in 0..surface.factors() {
        // `(int) (w * scaleX / RES_COARSE)`: Java's saturating cast
        let sw = MAX_SPLIT.min((w * scale_x / RES_COARSE).max(0.0) as usize);
        let sh = MAX_SPLIT.min((h * scale_y / RES_COARSE).max(0.0) as usize);
        if sw == 0 || sh == 0 {
            break;
        }
        let (frx, fry) = (w / sw as f64, h / sh as f64);
        let xcoords: Vec<f64> = (0..=sw).map(|i| x + i as f64 * frx).collect();
        let ycoords: Vec<f64> = (0..=sh).map(|i| y + i as f64 * fry).collect();
        let mut tree = Tree {
            surface,
            factor,
            grid: Vec::with_capacity(sh),
            sw,
            sh,
            linker,
            work,
        };
        let mut vertices = Vec::with_capacity(sw + 1);
        for &xc in &xcoords {
            vertices.push(tree.eval(xc, ycoords[0])?);
        }
        for i in 1..=sh {
            let mut prev = tree.eval(xcoords[0], ycoords[i])?;
            let fy = ycoords[i] - 0.5 * fry;
            let mut row = Vec::with_capacity(sw);
            for j in 1..=sw {
                let cur = tree.eval(xcoords[j], ycoords[i])?;
                let mut rect = Rect {
                    evals: [vertices[j - 1], vertices[j], cur, prev],
                    x: j - 1,
                    y: i - 1,
                    shares: 0xff,
                    status: 0,
                    fx: frx,
                    fy: fry,
                    singular: false,
                    x1: xcoords[j - 1],
                    y1: ycoords[i - 1],
                };
                rect.status = edge_config(&rect);
                let fx = xcoords[j] - 0.5 * frx;
                tree.work = tree.work.checked_sub(1)?;
                let (dx, dy) = surface.gradient(fx, fy);
                // `DoubleUtil.isZero(|dx| + |dy|, 0.001)`
                if (dx.abs() + dy.abs()).abs() < 0.001 {
                    rect.singular = true;
                }
                row.push(rect);
                vertices[j - 1] = prev;
                prev = cur;
            }
            vertices[sw] = prev;
            tree.grid.push(row);
        }
        // `plotGid`
        for i in 0..sh {
            for j in 0..sw {
                if tree.grid[i][j].status != EMPTY {
                    let rect = tree.grid[i][j];
                    tree.plot(&rect, 0)?;
                }
            }
        }
        work = tree.work;
        linker = tree.linker;
    }
    linker.flush();
    Some(linker.output)
}

/// The end of `GeoImplicitCurve.doUpdatePath`: a factor that is a circle of
/// radius 0, which the quadtree cannot see, adds its point.
pub(crate) fn add_single_points(factors: &[&[Vec<f64>]], points: &mut Vec<LocusPoint>) {
    let get = |coeff: &[Vec<f64>], x: usize, y: usize| {
        coeff
            .get(x)
            .and_then(|row| row.get(y))
            .copied()
            .unwrap_or(0.0)
    };
    // `DoubleUtil.isEpsilon(e, 1)`
    let eps = |e: f64| {
        e.abs().partial_cmp(&crate::tol::STANDARD_PRECISION) != Some(std::cmp::Ordering::Greater)
    };
    for coeff in factors {
        if coeff.len() != 3 || coeff[0].len() != 3 {
            continue;
        }
        // the reference's names, with `coeff[x][y]`
        let xx = get(coeff, 0, 2);
        let xy = get(coeff, 1, 1);
        let yy = get(coeff, 2, 0);
        let x = get(coeff, 1, 0);
        let y = get(coeff, 0, 1);
        let constant = get(coeff, 0, 0);
        let (px, py) = (-x / 2.0 / xx, -y / 2.0 / xx);
        if eps(xy)
            && eps(get(coeff, 1, 2))
            && eps(get(coeff, 2, 1))
            && eps(get(coeff, 2, 2))
            && !eps(yy)
            && eps(xx / yy - 1.0)
            && eps(px * px + py * py - constant / xx)
        {
            for line_to in [false, true, false] {
                points.push(LocusPoint {
                    x: px,
                    y: py,
                    line_to,
                });
            }
        }
    }
}

/// `AdaptiveQuadTree.polishPointOnPath`: a step along the gradient from the
/// point, then bisection to the curve when the step crosses it.
pub(crate) fn polish(surface: &impl Surface, window: Window, (px, py): (f64, f64)) -> (f64, f64) {
    let on_screen = |v: f64, mn: f64, mx: f64| {
        if v.is_nan() || v.is_infinite() || v < mn || v > mx {
            (mn + mx) * 0.5
        } else {
            v
        }
    };
    let is_zero = |v: f64| v.abs() < crate::tol::STANDARD_PRECISION;
    let Window { x, y, w, h, .. } = window;
    let mut x1 = on_screen(px, x, x + w);
    let mut y1 = on_screen(py, y, y + h);
    let mut d1 = surface.value(x1, y1);
    if is_zero(d1) {
        return (x1, y1);
    }
    let (dx, dy) = surface.gradient(x1, y1);
    let length = dx.hypot(dy);
    let mv = w.max(h) / MAX_SPLIT as f64;
    let mut x2 = x1 - mv * (dx / length) * java_signum(d1);
    let mut y2 = y1 - mv * (dy / length) * java_signum(d1);
    let mut d2 = surface.value(x2, y2);
    if d2 * d1 <= 0.0 {
        let (mut mx, mut my) = (x1, y1);
        let mut count = 0;
        while count < 64 && !is_zero(d2) {
            mx = 0.5 * (x1 + x2);
            my = 0.5 * (y1 + y2);
            let md = surface.value(mx, my);
            if is_zero(md) {
                return (mx, my);
            }
            if d1 * md <= 0.0 {
                d2 = md;
                x2 = mx;
                y2 = my;
            } else {
                d1 = md;
                x1 = mx;
                y1 = my;
            }
            count += 1;
        }
        return (mx, my);
    }
    (px, py)
}

/// `Math.signum`.
fn java_signum(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle() -> Vec<Vec<f64>> {
        // x^2 + y^2 - 4
        vec![vec![-4.0, 0.0, 1.0], vec![0.0], vec![1.0]]
    }

    #[test]
    fn a_circle_is_traced_close_to_the_curve() {
        let coeff = circle();
        let surface = Polynomial {
            full: &coeff,
            factors: vec![&coeff],
        };
        let window = Window::new(crate::kernel::locus::HEADLESS_VIEW);
        let points = trace(&surface, window).unwrap();
        assert!(points.len() > 100);
        for p in &points {
            assert!((p.x.hypot(p.y) - 2.0).abs() < 1e-3, "{p:?}");
        }
        // two pieces, each monotone in x
        assert_eq!(points.iter().filter(|p| !p.line_to).count(), 2);
    }

    #[test]
    fn polish_moves_a_point_onto_the_curve() {
        let coeff = circle();
        let surface = Polynomial {
            full: &coeff,
            factors: vec![&coeff],
        };
        let window = Window::new(crate::kernel::locus::HEADLESS_VIEW);
        let (x, y) = polish(&surface, window, (1.43, 1.43));
        assert!((x.hypot(y) - 2.0).abs() < 1e-7);
    }
}
