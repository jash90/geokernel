// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HitDetector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Hits.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawSlider.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawBoolean.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawLine.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawSegment.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawRay.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawVector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawConic.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawConicPart.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawLocus.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawBoxPlot.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPieChart.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawParametricCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawInequality.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPolygon.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPolyLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/DefaultGeoPriorityComparator.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/GeoClass.java
//   source/shared/common/src/main/java/org/geogebra/common/main/App.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Hit testing of the visible objects under a screen position, with no UI
//! types, following the reference app:
//!
//! - every object is tested against a square of half-width `threshold`
//!   around the pointer (`App.getCapturingThreshold`: 3 px for the mouse,
//!   9 px for a finger; a finger that hits nothing tries again at 27 px,
//!   `HitDetector.setHits(GPoint, PointerEventType)`);
//! - a point is hit within `r = max(size, threshold + 12)`
//!   (`DrawPoint.hit`, `SELECTION_RADIUS_MIN`); a line, segment, ray or
//!   vector when its line crosses the square (`Line2D.intersects`); a circle
//!   when its stroked outline crosses the square (`DrawConic.hit`). Other
//!   curves use the same stroked-boundary square: the stroke is half as wide
//!   as the thickness of the object, and a conic or locus without a stroke is
//!   not hit; a function is hit without its stroke. A polygon is hit when the
//!   square crosses its outline, or lies inside it (it is filled; for a
//!   filled polygon wider than 20 px the square is the mouse's,
//!   `DrawPolygon.hit`, `getFillingHitThreshold`);
//! - a text is hit within its painted rectangle (`DrawText.hit`), without
//!   a capture threshold.
//! - of the objects hit, one is chosen (`EuclidianController.chooseGeo` on
//!   `Hits.getTopHits` with the polygons removed when anything else is hit,
//!   as `handleMousePressedForMoveMode` does): a single selected object that
//!   is hit stays chosen; points win over everything (the free point made
//!   last, else a single point, else the point made first). In the absence
//!   of points an input box, text, or drawn number has priority over a
//!   segment. Among the remaining candidates choose the first segment,
//!   then the object drawn on top (outlines before fillings, then drawing
//!   priority, then the one made last).
//!
//! Choosing streams over the objects once with a few numbers, so a hit test
//! allocates nothing (the window asks it for the hover every frame).

use crate::interact::ViewTransform;
use crate::metrics::Metrics;
use geo_kernel::algo::{arc::ArcData, vector};
use geo_kernel::kernel::{Construction, Id, Kind, Value};
use geo_kernel::plot::{Frame, Path};
use geo_kernel::{ConicData, ConicType, LocusPoint};
use std::f64::consts::TAU;

/// `DrawPolygon.MIN_HITTING_SIZE`: a filled polygon wider than this is hit
/// with the mouse's square whatever the pointer.
const MIN_HITTING_SIZE: f64 = 20.0;

/// A press of the move tool on a side of a polygon takes hold of the
/// polygon when `true`. `false` follows the desktop reference (scenario
/// `press_on_polygon_edge_does_nothing` in the parity capture): the side is
/// selected and dragged. The window reads it through `app::OwnerRules`.
pub const SIDE_TAKES_THE_POLYGON: bool = false;

/// How far from the pointer an object is still hit, for one press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// The half-width of the square around the pointer.
    pub threshold: f64,
    /// A second, larger square when the first one hits nothing (a finger).
    pub retry: Option<f64>,
    /// Added to the threshold for the radius of a point.
    pub point_min: f64,
    /// The mouse's threshold (big filled polygons use it for any pointer).
    pub mouse: f64,
}

impl Reach {
    /// The reach of a press by a finger (`touch`) or the mouse, from the
    /// profile's numbers (`App.getCapturingThreshold`).
    pub fn of(m: &Metrics, touch: bool) -> Reach {
        let threshold = if touch {
            m.touch_threshold
        } else {
            m.mouse_threshold
        };
        Reach {
            threshold,
            retry: touch.then_some(threshold * m.touch_retry_factor),
            point_min: m.point_selection_min,
            mouse: m.mouse_threshold,
        }
    }

    /// A square of half-width `threshold`, without a retry.
    pub fn square(threshold: f64) -> Reach {
        Reach {
            threshold,
            retry: None,
            point_min: Metrics::desktop().point_selection_min,
            mouse: threshold,
        }
    }
}

/// How an object is hit (`GeoElement.HitType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HitType {
    /// Its inside (a polygon is always hit this way, `GeoPolygon
    /// .getLastHitType`).
    Filling,
    /// A point, or the outline of a curve.
    Boundary,
    SliderKnob,
}

fn point_hit(s: (f64, f64), p: (f64, f64), radius: f64) -> bool {
    let (dx, dy) = (s.0 - p.0, s.1 - p.1);
    dx.abs() < radius && dx * dx + dy * dy <= radius * radius
}

/// Whether the closed square of half-width `t` around `p` meets the segment
/// `a`-`b` (Liang-Barsky clipping).
fn segment_meets_square(a: (f64, f64), b: (f64, f64), p: (f64, f64), t: f64) -> bool {
    clip_segment(a, b, p, t, false)
}

fn clip_segment(a: (f64, f64), b: (f64, f64), p: (f64, f64), t: f64, open: bool) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for (q, d) in [
        (a.0 - (p.0 - t), -dx),
        ((p.0 + t) - a.0, dx),
        (a.1 - (p.1 - t), -dy),
        ((p.1 + t) - a.1, dy),
    ] {
        if d == 0.0 {
            if q < 0.0 || (open && q == 0.0) {
                return false;
            }
        } else {
            let r = q / d;
            if d < 0.0 {
                lo = lo.max(r);
            } else {
                hi = hi.min(r);
            }
        }
    }
    if open {
        lo < hi
    } else {
        lo <= hi
    }
}

/// Whether the stroke of the segment `a`..`b`, `half` wide on each side, meets
/// the square of half-width `t` around `p`.
fn stroke_meets_square(a: (f64, f64), b: (f64, f64), p: (f64, f64), t: f64, half: f64) -> bool {
    let (nx, ny) = (a.1 - b.1, b.0 - a.0);
    let distance = nx * (p.0 - a.0) + ny * (p.1 - a.1);
    segment_meets_square(a, b, p, t + half)
        && distance.abs() <= t * (nx.abs() + ny.abs()) + half * nx.hypot(ny)
}

/// The square is closed: rounding must not lose a line on its border.
const TIE: f64 = 1.0 + 1e-9;

/// Whether the infinite line through `a` and `b` meets the square of
/// half-width `t` around `p`: the line's distance to the centre, measured
/// along its normal, is at most the square's extent along it.
fn line_meets_square(a: (f64, f64), b: (f64, f64), p: (f64, f64), t: f64) -> bool {
    let (nx, ny) = (a.1 - b.1, b.0 - a.0);
    if nx == 0.0 && ny == 0.0 {
        return false;
    }
    (nx * (p.0 - a.0) + ny * (p.1 - a.1)).abs() <= TIE * t * (nx.abs() + ny.abs())
}

pub use geo_kernel::algo::vector::vector_head;

/// What the stroke of an object adds to each side of its outline, in pixels:
/// it is half as wide as the thickness (`Drawable.updateStrokes`).
fn half_stroke(c: &Construction, id: Id) -> f64 {
    f64::from(c.drawing_style(id).line_thickness) / 4.0
}

fn vector_meets_square(
    c: &Construction,
    style: Id,
    from: (f64, f64),
    tip: (f64, f64),
    p: (f64, f64),
    t: f64,
) -> bool {
    if ![from.0, from.1, tip.0, tip.1].iter().all(|v| v.is_finite()) {
        return false;
    }
    let thickness = f64::from(c.drawing_style(style).line_thickness);
    let open = c.appearance(style).vector_arrow.unwrap_or(false);
    let half = half_stroke(c, style);
    let head = vector_head(from, tip, thickness, open);
    // the shaft ends where a closed head begins (`DefaultVectorShape.body`)
    let end = head.filter(|_| !open).map_or(tip, |[left, _, right]| {
        ((left.0 + right.0) / 2.0, (left.1 + right.1) / 2.0)
    });
    stroke_meets_square(from, end, p, t, half)
        || head.is_some_and(|head| {
            if open {
                stroke_meets_square(head[0], tip, p, t, half)
                    || stroke_meets_square(tip, head[2], p, t, half)
            } else {
                area_meets_square(&head, p, t)
            }
        })
}

/// Shape preparation and vertex reads allowed across one hit query.
pub(crate) const SHAPE_HIT_WORK: usize = 4096;

/// The steps of a turtle's path one unit of the shape work pays for: one
/// path as long as they come costs less than the whole work of a query.
const TURTLE_STEPS_A_UNIT: usize = 32;

/// Evaluation work (`geo_kernel::expr::work_done`) one hit query may spend
/// on the drawn paths of curves and on whether regions are drawn, as much as
/// one frame spends on regions.
const PLOT_HIT_WORK: u64 = 262_144;

/// What a plot costs besides the evaluations it makes.
const PLOT_COST: u64 = 2_048;

/// What asking whether a region is drawn costs besides the work it counts.
const REGION_COST: u64 = 256;

/// The work after which a plot stops where it is (`plot::DRAW_DEADLINE`).
const PLOT_END: u64 = 65_408;

struct ShapeWork {
    left: usize,
    plots: u64,
    refused: bool,
    // Tools that project a point onto the whole path also need its
    // preparation to fit. A hover or selection only needs one real edge.
    require_whole: bool,
}

impl ShapeWork {
    fn new() -> Self {
        Self {
            left: SHAPE_HIT_WORK,
            plots: PLOT_HIT_WORK,
            refused: false,
            require_whole: false,
        }
    }

    /// The drawn paths of a curve in screen pixels, while the plots of this
    /// query have work left, and whether they are the whole curve. The last
    /// plot may run over by the bound of a single one.
    fn plot(&mut self, c: &Construction, id: Id, tr: &ViewTransform) -> (Vec<Path>, bool) {
        use geo_kernel::expr::work_done;
        if self.plots == 0 {
            return (Vec::new(), false);
        }
        let frame = frame_of(tr);
        let start = work_done();
        let paths = geo_kernel::plot::cartesian_plot(c, id, &frame).paths;
        let spent = work_done().saturating_sub(start);
        self.plots = self.plots.saturating_sub(spent + PLOT_COST);
        let whole = spent < PLOT_END && frame.resolves();
        (on_screen(tr, &frame, paths), whole)
    }

    /// Whether the region `id` is drawn, which is taken for granted when
    /// this query has no work left.
    fn draws(&mut self, c: &Construction, id: Id) -> bool {
        if self.plots == 0 {
            return true;
        }
        let start = geo_kernel::expr::work_done();
        let drawn = c.draws_inequality(id);
        let spent = geo_kernel::expr::work_done().saturating_sub(start);
        self.plots = self.plots.saturating_sub(spent + REGION_COST);
        drawn
    }
}

/// The frame of the drawn paths of the view. It has one scale, so its pixels
/// are those of the screen only where the axes have the same scale.
fn frame_of(tr: &ViewTransform) -> Frame {
    let v = tr.view();
    Frame::fit(
        v,
        (v.xmax - v.xmin) * tr.xscale(),
        (v.ymax - v.ymin) * tr.yscale(),
    )
}

fn on_screen(tr: &ViewTransform, frame: &Frame, mut paths: Vec<Path>) -> Vec<Path> {
    for at in paths.iter_mut().flatten() {
        let (x, y) = frame.screen_to_world(at.0, at.1);
        *at = tr.world_to_screen(x, y);
    }
    paths
}

/// How the object `id` is hit by the square of half-width `t` around `p`
/// (`mouse` is the mouse's threshold), or `None`.
pub fn hit(
    c: &Construction,
    id: Id,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    reach: &Reach,
) -> Option<HitType> {
    hit_with_list_budget(c, id, tr, p, t, reach, &mut {
        geo_kernel::expr::MAX_CANVAS_LIST_ITEMS
    })
}

/// A shape hit sharing the caller's list budget with the other hits in its pass.
pub fn hit_with_list_budget(
    c: &Construction,
    id: Id,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    reach: &Reach,
    list_items_left: &mut usize,
) -> Option<HitType> {
    hit_with_work(
        c,
        id,
        tr,
        p,
        t,
        reach,
        (list_items_left, &mut ShapeWork::new()),
    )
}

fn hit_with_work(
    c: &Construction,
    id: Id,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    reach: &Reach,
    (list_items_left, shape_work): (&mut usize, &mut ShapeWork),
) -> Option<HitType> {
    if c.number_off_drawing(id) {
        return None;
    }
    let to_screen = |x: f64, y: f64| tr.world_to_screen(x, y);
    let boundary = |hit: bool| hit.then_some(HitType::Boundary);
    if matches!(c.def(id), geo_kernel::Def::Chart(def) if def.is_box_plot()) {
        return boundary(box_plot_hit(c.chart(id)?, tr, p, t, shape_work));
    }
    if c.kind(id) == Kind::Number && c.is_function_area(id) {
        // a sum takes the square of the mouse from every pointer
        // (`DrawUpperLowerSum.hit`, `DrawIntegral.hit`)
        let sum = c.sum_area(id).is_some();
        let t = if sum { reach.mouse } else { t };
        let window = [
            tr.screen_to_world(p.0 - t, p.1).0,
            tr.screen_to_world(p.0 + t, p.1).0,
        ];
        let mut found = false;
        if sum {
            geo_kernel::plot::area::sum(c, id, window, |world| {
                let points = world.map(|(x, y)| to_screen(x, y));
                found |= polygon_hit(&points, p, t, reach);
            });
        } else if let Some(([a, b], _, _)) = c.integral_area(id) {
            if a > window[1] || b < window[0] {
                return None;
            }
            let Some(left) = shape_work.left.checked_sub(CURVE_HIT_COST) else {
                shape_work.refused = true;
                return None;
            };
            shape_work.left = left;
            if let Some(mut contour) = geo_kernel::plot::area::integral(c, id, &frame_of(tr)) {
                for position in &mut contour {
                    *position = to_screen(position.0, position.1);
                }
                found = area_meets_square(&contour, p, t);
            }
        }
        return found.then_some(HitType::Filling);
    }
    let scale = (tr.xscale(), tr.yscale());
    if let Some(triangle) = crate::slope::triangle(c, id, scale, to_screen) {
        return area_meets_square(&triangle.corners, p, t).then_some(HitType::Filling);
    }
    match c.value(id) {
        Value::List { .. } => {
            use std::ops::ControlFlow;
            let mut result = None;
            let angle_style = crate::properties::file_tags(c, None, id).list_angle_style();
            let list = c.elements(id)?;
            list.canvas_members(c, list_items_left, |member| {
                let found = if let Some(object) = member.object {
                    let cost = match member.value {
                        Value::Locus { len } => (len as usize).min(MAX_CANVAS_LOCUS_SAMPLES) / 320,
                        Value::PenStroke { len } => len as usize / 8,
                        Value::Function | Value::FunctionNVar => MEMBER_FUNCTION_COST,
                        _ => 0,
                    };
                    let Some(left) = shape_work.left.checked_sub(cost) else {
                        shape_work.refused = true;
                        return ControlFlow::Break(());
                    };
                    shape_work.left = left;
                    hit_with_work(
                        c,
                        object,
                        tr,
                        p,
                        t,
                        reach,
                        (&mut { geo_kernel::expr::MAX_CANVAS_LIST_ITEMS }, shape_work),
                    )
                } else if let Some(part) = member.part() {
                    if part_meets_square(&part, tr, p, t, half_stroke(c, id)) {
                        Some(HitType::Boundary)
                    } else {
                        (filled(c, id) && part_region_meets_square(&part, tr, p, t))
                            .then_some(HitType::Filling)
                    }
                } else if let Some(vertices) = member.vertices() {
                    let cost = vertices.len().div_ceil(16);
                    let Some(left) = shape_work.left.checked_sub(cost) else {
                        shape_work.refused = true;
                        return ControlFlow::Break(());
                    };
                    shape_work.left = left;
                    let polyline = vertices.windows(2).any(|pair| {
                        let [Some(a), Some(b)] = pair else {
                            return false;
                        };
                        let half = half_stroke(c, id);
                        stroke_meets_square(to_screen(a.0, a.1), to_screen(b.0, b.1), p, t, half)
                    });
                    match member.value {
                        Value::Polygon { .. } if vertices.iter().all(Option::is_some) => {
                            let points: Vec<_> = vertices
                                .iter()
                                .flatten()
                                .map(|&(x, y)| to_screen(x, y))
                                .collect();
                            // the opacity a file gave the list is not
                            // known here
                            let empty = c.appearance(id).fill_opacity == Some(0.0);
                            let hit = if filled(c, id) || !empty {
                                polygon_hit(&points, p, t, reach)
                            } else {
                                closed_line_meets_square(&points, p, t)
                            };
                            hit.then_some(HitType::Filling)
                        }
                        _ => boundary(polyline),
                    }
                } else if matches!(member.value, Value::Circle { .. } | Value::Conic { .. }) {
                    let conic = member.conic(c);
                    let on_boundary = match member.value {
                        Value::Circle { .. } => primitive_meets_square(
                            member.value,
                            tr,
                            p,
                            t,
                            half_stroke(c, id),
                            reach,
                        ),
                        _ => conic
                            .as_ref()
                            .is_some_and(|d| conic_hit(d, tr, p, t, half_stroke(c, id), reach)),
                    };
                    boundary(on_boundary).or_else(|| {
                        (filled(c, id) && in_region(c, member.value, id, conic.as_ref(), tr, p))
                            .then_some(HitType::Filling)
                    })
                } else if matches!(member.value, Value::Curve { .. }) {
                    let Some(left) = shape_work.left.checked_sub(CURVE_HIT_COST) else {
                        shape_work.refused = true;
                        return ControlFlow::Break(());
                    };
                    shape_work.left = left;
                    // the canvas draws a member from as many samples as
                    // the outline has, so this needs no work of its own
                    let frame = frame_of(tr);
                    curve_hit(
                        tr,
                        p,
                        (t, outline_stroke(c, id)),
                        filled(c, id),
                        inverse_fill(c, id),
                        (on_screen(tr, &frame, member.curve_paths(c, &frame)), true),
                        |visit| {
                            member.curve_samples(c, visit);
                        },
                    )
                } else if matches!(member.value, Value::Function) {
                    let Some(left) = shape_work.left.checked_sub(MEMBER_FUNCTION_COST) else {
                        shape_work.refused = true;
                        return ControlFlow::Break(());
                    };
                    shape_work.left = left;
                    boundary(function_meets_square(tr, p, t, |x| {
                        member.function_sample(c, x)
                    }))
                } else {
                    boundary(match member.value {
                        Value::Number(_) => member.angle(c).is_some_and(|angle| {
                            angle_hit(c, id, angle.with_style(angle_style), tr, p)
                        }),
                        Value::Vector { x, y } => {
                            vector_meets_square(c, id, to_screen(0.0, 0.0), to_screen(x, y), p, t)
                        }
                        value => primitive_meets_square(value, tr, p, t, half_stroke(c, id), reach),
                    })
                };
                if found.is_some() {
                    result = found;
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            });
            result
        }
        // `DrawConic.hit`: a filled circle or conic is hit inside.
        value @ (Value::Circle { .. } | Value::Conic { .. }) if filled(c, id) => {
            let boundary = match value {
                Value::Circle { .. } => {
                    primitive_meets_square(value, tr, p, t, half_stroke(c, id), reach)
                }
                Value::Conic { .. } => c
                    .conic(id)
                    .is_some_and(|d| conic_hit(&d, tr, p, t, half_stroke(c, id), reach)),
                _ => unreachable!("a circle or a conic"),
            };
            boundary.then_some(HitType::Boundary).or_else(|| {
                in_region(c, value, id, c.conic(id).as_ref(), tr, p).then_some(HitType::Filling)
            })
        }
        // `DrawTurtle.hit`: the path, not the animal
        Value::Point { .. } if c.turtle(id).is_some() => {
            let turtle = c.turtle(id)?;
            let cost = 1 + turtle.drawn_steps() / TURTLE_STEPS_A_UNIT;
            let Some(left) = shape_work.left.checked_sub(cost) else {
                shape_work.refused = true;
                return None;
            };
            shape_work.left = left;
            let mut met = false;
            turtle.walk(to_screen, |a, b, _| {
                met = met || segment_meets_square(a, b, p, t);
            })?;
            boundary(met)
        }
        value @ (Value::Point { .. }
        | Value::Line { .. }
        | Value::Segment { .. }
        | Value::Ray { .. }
        | Value::Circle { .. }) => {
            let half = half_stroke(c, id);
            boundary(primitive_meets_square(value, tr, p, t, half, reach))
        }
        Value::Vector { x, y } => {
            // the start point the window or the file gave it, else the kernel's
            let (x0, y0) = match crate::start_point::vector(c, id) {
                Some(start) => start?,
                None => vector::start_with_work(c, id, &mut shape_work.left)?,
            };
            boundary(vector_meets_square(
                c,
                id,
                to_screen(x0, y0),
                to_screen(x0 + x, y0 + y),
                p,
                t,
            ))
        }
        // Degenerate parts may have drawable rays despite an infinite measure.
        Value::Arc { .. } | Value::Sector { .. } | Value::Undefined => {
            let part = c.arc(id)?;
            if part_meets_square(&part, tr, p, t, half_stroke(c, id)) {
                Some(HitType::Boundary)
            } else {
                (filled(c, id) && part_region_meets_square(&part, tr, p, t))
                    .then_some(HitType::Filling)
            }
        }
        Value::Conic { .. } => {
            let d = c.conic(id)?;
            boundary(conic_hit(&d, tr, p, t, half_stroke(c, id), reach))
        }
        // `DrawLocus.hit`: the drawn pieces of the traced curve
        Value::ImplicitCurve if half_stroke(c, id) > 0.0 => {
            let Some(left) = shape_work.left.checked_sub(256) else {
                shape_work.refused = true;
                return None;
            };
            shape_work.left = left;
            // Use the same adaptive trace and cache entry as the drawable.
            let frame = frame_of(tr);
            if !frame.resolves() {
                return None;
            }
            let (xmin, ymax) = frame.screen_to_world(0.0, 0.0);
            let (xmax, ymin) = frame.screen_to_world(frame.width(), frame.height());
            let scale = frame.scale();
            let points = c.implicit_locus(id, [xmin, xmax, ymin, ymax, scale, scale])?;
            let half = half_stroke(c, id);
            let met = points.windows(2).any(|pair| {
                pair[1].line_to
                    && stroke_meets_square(
                        tr.world_to_screen(pair[0].x, pair[0].y),
                        tr.world_to_screen(pair[1].x, pair[1].y),
                        p,
                        t,
                        half,
                    )
            });
            boundary(met)
        }
        // `DrawInequality.hit` for a Boolean function of one variable, which
        // has no graph; the view does not show one with other borders than
        // polynomials.
        Value::Function if c.is_boolean_function(id) => {
            let of_y = c.line_inequality(id)?;
            if !of_y
                && crate::properties::file_tag(c, None, id, "showOnAxis", "val") == Some("true")
                && (p.1 - to_screen(0.0, 0.0).1).abs() > t
            {
                return None;
            }
            region_hit(c, id, tr, p)
        }
        // no stroke: the values at the pointer are compared
        Value::Function => boundary(function_meets_square(tr, p, t, |x| c.function_value(id, x))),
        // `DrawParametricCurve.hit`: the stroked path, or the inside when filled.
        Value::Curve { .. } => {
            let Some(left) = shape_work.left.checked_sub(CURVE_HIT_COST) else {
                shape_work.refused = true;
                return None;
            };
            shape_work.left = left;
            let drawn = shape_work.plot(c, id, tr);
            curve_hit(
                tr,
                p,
                (t, outline_stroke(c, id)),
                filled(c, id),
                inverse_fill(c, id),
                drawn,
                |visit| {
                    geo_kernel::plot::cartesian_samples(c, id, visit);
                },
            )
        }
        // `DrawInequality.hit`: the region at the pointer or 4 px beside it.
        // A numeric function of two variables is no region and is not hit, nor
        // is a region that the view never shows.
        Value::FunctionNVar if c.is_plane_inequality(id) => {
            region_hit(c, id, tr, p).filter(|_| shape_work.draws(c, id))
        }
        // A free angle with an interval is a slider (`DrawSlider` draws a
        // `GeoAngle` as it draws a `GeoNumeric`).
        Value::Number(_) if c.kind(id) == Kind::Angle && !is_slider(c, id) => {
            let angle = c.angle_geometry(id)?;
            angle_hit(c, id, angle, tr, p).then_some(HitType::Filling)
        }
        Value::Number(_) if c.kind(id) == Kind::Number || is_slider(c, id) => {
            let slider =
                c.slider_geometry(id, (tr.xscale(), tr.yscale()), |(x, y)| to_screen(x, y))?;
            if knob_hit(slider, p, t) {
                Some(HitType::SliderKnob)
            } else {
                boundary(slider_track_hit(c, id, slider, p, t))
            }
        }
        Value::Text => {
            let [x0, y0, x1, y1] = c.text_pixel_rect(id, to_screen)?.map(f64::from);
            ((x0..x1).contains(&p.0) && (y0..y1).contains(&p.1)).then_some(HitType::Filling)
        }
        Value::Image => {
            let image = c.image(id)?;
            image.source_rect()?;
            if image.style.background {
                return None;
            }
            let quad = c.image_quad_with_scales(id, tr.xscale(), tr.yscale())?;
            let positions = quad.map(|[x, y]| {
                if image.placement.is_screen() {
                    (x, y)
                } else {
                    to_screen(x, y)
                }
            });
            crate::shape::contains(&positions, p).then_some(HitType::Filling)
        }
        Value::PieChart => {
            let pie = c.chart(id)?.pie.as_ref()?;
            let (x, y) = tr.screen_to_world(p.0, p.1);
            let (cx, cy) = pie.center;
            // squared, so a negative radius hits as its absolute value does
            ((x - cx).powi(2) + (y - cy).powi(2) <= pie.radius * pie.radius)
                .then_some(HitType::Filling)
        }
        Value::Locus { .. } if filled(c, id) || half_stroke(c, id) > 0.0 => {
            let locus = c.locus(id)?;
            let half = outline_stroke(c, id);
            boundary(locus_meets_square(&locus.points, to_screen, p, t, half))
        }
        Value::Button => {
            let look = crate::widget::Look::of(c, None, id);
            let [x, y, width, height] = look.screen_rect(c, id, tr);
            ((x..x + width).contains(&p.0) && (y..y + height).contains(&p.1))
                .then_some(HitType::Filling)
        }
        Value::InputBox => {
            let look = crate::widget::Look::of(c, None, id);
            let [left, y, width, height] = look.screen_rect(c, id, tr);
            // `hitWidgetBounds` goes from the caption on and leaves out the
            // gap before the field; a formula has a field of its own
            let x = crate::widget::screen_position(c, id, tr)[0];
            let caption = left - 2.0;
            let within = |right: f64| p.0 > x && p.0 < right && p.1 > y && p.1 < y + height;
            let field = look.input_field(c, None, id, tr);
            let hit = if field.formula.is_some() {
                let [left, top, width, height] = field.rect;
                within(caption)
                    || (left..left + width).contains(&p.0) && (top..top + height).contains(&p.1)
            } else {
                within(caption + width)
            };
            hit.then_some(HitType::Filling)
        }
        Value::Bool(_) => {
            use geo_kernel::kernel::control::CHECKBOX_HIT_SIZE;
            let (x, y) = c.checkbox_position(id)?;
            let extent = CHECKBOX_HIT_SIZE;
            ((x..x + extent).contains(&p.0) && (y..y + extent).contains(&p.1))
                .then_some(HitType::Filling)
        }
        Value::Polygon { .. } => {
            let pts = hit_vertices(c, id, tr, shape_work)?;
            let hit = if filled(c, id) {
                polygon_hit(&pts, p, t, reach)
            } else {
                closed_line_meets_square(&pts, p, t)
            };
            hit.then_some(HitType::Filling)
        }
        Value::PolyLine { .. } => {
            use geo_kernel::algo::polygon::PolygonDef;
            use geo_kernel::expr::Element;
            use geo_kernel::Def;
            if !shape_work.require_whole {
                match c.def(id) {
                    Def::Polygon(PolygonDef::PolyLineFromList(source)) => {
                        // The stored PolyLine value was made only after
                        // checking every element of this list was a point.
                        let list = c.elements(source)?;
                        return boundary(polyline_hit(
                            list.len(),
                            |i| match list.get(i)? {
                                Element::Value(Kind::Point, Value::Point { x, y }) => {
                                    Some(to_screen(x, y))
                                }
                                _ => None,
                            },
                            p,
                            (t, half_stroke(c, id)),
                            shape_work,
                        ));
                    }
                    Def::Polygon(PolygonDef::PolyLine(vertices)) => {
                        let ids = c.list(vertices);
                        return boundary(polyline_hit(
                            ids.len(),
                            |i| c.point(ids[i]).map(|(x, y)| to_screen(x, y)),
                            p,
                            (t, half_stroke(c, id)),
                            shape_work,
                        ));
                    }
                    _ => {}
                }
            }
            let pts = hit_vertices(c, id, tr, shape_work)?;
            let half = half_stroke(c, id);
            boundary(
                pts.windows(2)
                    .any(|e| stroke_meets_square(e[0], e[1], p, t, half)),
            )
        }
        Value::PenStroke { .. } if half_stroke(c, id) > 0.0 => {
            let runs = c.stroke(id)?.runs(STROKE_STEPS);
            let half = half_stroke(c, id);
            boundary(runs.iter().any(|run| {
                let pts: Vec<_> = run.iter().map(|&(x, y)| tr.world_to_screen(x, y)).collect();
                match pts.as_slice() {
                    // a lone point is drawn as the round cap of the pen
                    &[q] => stroke_meets_square(q, q, p, t, half),
                    _ => pts
                        .windows(2)
                        .any(|e| stroke_meets_square(e[0], e[1], p, t, half)),
                }
            }))
        }
        _ => None,
    }
}

/// GGeneralPathD stores float coordinates. Before conversion,
/// GeneralPathClipped nudges the end of a near-zero segment to the right.
fn chart_path_hit<const N: usize>(input: [(f64, f64); N], p: (f64, f64), t: f64) -> bool {
    if input.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return false;
    }
    let mut previous = None;
    let points = input.map(|(mut x, y)| {
        if let Some((u, v)) = previous.replace((x, y)) {
            if (x - u).abs() < 0.01 && (x - u).hypot(y - v) < 0.01 {
                x += 0.01;
            }
        }
        (f64::from(x as f32), f64::from(y as f32))
    });
    if N > 2 && crate::shape::contains(&points, p) {
        return true;
    }
    t > 0.0
        && (0..if N > 2 { N } else { 1 })
            .any(|i| clip_segment(points[i], points[(i + 1) % N], p, t, true))
}

/// DrawBoxPlot.hit considers the interior even for a transparent box.
/// Only a path crossing the inside of the hit square reaches it.
fn box_plot_hit(
    chart: &geo_kernel::algo::charts::ChartData,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    work: &mut ShapeWork,
) -> bool {
    use geo_kernel::algo::charts::ChartMark;
    let Some(paths) = crate::chart_parts::box_plot_paths(chart) else {
        return false;
    };
    let mut charge = |count| {
        if let Some(left) = work.left.checked_sub(count) {
            work.left = left;
            true
        } else {
            work.left = 0;
            work.refused = true;
            false
        }
    };
    if !charge(chart.marks.len() - paths.outliers.len()) {
        return false;
    }
    let screen = |(u, v)| tr.world_to_screen(u, v);
    if chart_path_hit(paths.around.map(screen), p, t)
        || paths
            .lines
            .iter()
            .any(|line| chart_path_hit(line.map(screen), p, t))
    {
        return true;
    }
    for mark in paths.outliers {
        if !charge(1) {
            return false;
        }
        if let ChartMark::Cross(at) = *mark {
            let (x, y) = screen(at);
            if [4., -4.]
                .into_iter()
                .any(|r| chart_path_hit([(x - 4., y - r), (x + 4., y + r)], p, t))
            {
                return true;
            }
        }
    }
    false
}

/// `DrawPolygon.hit` without a filling: only the outline is hit.
fn closed_line_meets_square(points: &[(f64, f64)], p: (f64, f64), t: f64) -> bool {
    let n = points.len();
    (0..n).any(|i| segment_meets_square(points[i], points[(i + 1) % n], p, t))
}

/// `Area.intersects`: an edge on the border of the square is outside.
fn area_meets_square(points: &[(f64, f64)], p: (f64, f64), t: f64) -> bool {
    closed_line_meets_square(points, p, t - 1e-9) || crate::shape::contains(points, p)
}

/// `DrawPolygon.hit` with a filling: the hit square reaches the region or its
/// boundary.
fn polygon_hit(points: &[(f64, f64)], p: (f64, f64), t: f64, reach: &Reach) -> bool {
    let (xmin, xmax) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), &(x, _)| {
            (min.min(x), max.max(x))
        });
    let eps = if xmax - xmin > MIN_HITTING_SIZE {
        reach.mouse
    } else {
        t
    };
    closed_line_meets_square(points, p, eps)
        || [
            (p.0 - eps, p.1 - eps),
            (p.0 + eps, p.1 - eps),
            (p.0 + eps, p.1 + eps),
            (p.0 - eps, p.1 + eps),
        ]
        .into_iter()
        .any(|q| crate::shape::contains(points, q))
}

/// Whether the closed path through `points` or its inside meets the inside
/// of a view of `size` pixels (`EuclidianView.intersects`).
pub fn path_meets_view(points: &[(f64, f64)], (w, h): (f64, f64)) -> bool {
    let scaled = |i: usize| {
        let (x, y) = points[i % points.len()];
        (x / w, y / h)
    };
    let centre = (0.5, 0.5);
    // the reference takes an edge on the border for outside
    (0..points.len()).any(|i| segment_meets_square(scaled(i), scaled(i + 1), centre, 0.5 - 1e-9))
        || crate::shape::contains(points, (w / 2.0, h / 2.0))
}

fn angle_hit(
    c: &Construction,
    id: Id,
    angle: geo_kernel::kernel::angle::AngleGeometry,
    tr: &ViewTransform,
    p: (f64, f64),
) -> bool {
    let center = tr.world_to_screen(angle.center.0, angle.center.1);
    angle.contains_with_decoration(
        (p.0 - center.0, center.1 - p.1),
        c.angle_radius(id, angle, (tr.xscale() * tr.yscale()).sqrt()),
        c.appearance(id).right_angle.unwrap_or(true) && crate::describe::right_angle_style() != 0,
    )
}

/// Whether the drawable has a visible opacity or hatch (`GeoElement.isFilled`).
fn filled(c: &Construction, id: Id) -> bool {
    let appearance = c.appearance(id);
    let opacity = crate::fill::opacity(c, None, id);
    let hatch = appearance
        .fill
        .as_ref()
        .or_else(|| appearance.saved_fill.as_ref()?.style.as_ref())
        .is_some_and(|fill| fill.is_hatch());
    opacity > 0.0 || hatch
}

fn inverse_fill(c: &Construction, id: Id) -> bool {
    let appearance = c.appearance(id);
    appearance
        .fill
        .as_ref()
        .and_then(|fill| fill.inverse)
        .or_else(|| appearance.saved_fill.as_ref()?.style.as_ref()?.inverse)
        .unwrap_or(false)
}

/// `DrawConic.hit` for a filled circle or conic: whether the square around
/// `p` reaches the region the fill covers, which is where `isInRegion`
/// holds: inside a circle, an ellipse or a parabola, and outside the
/// branches of a hyperbola; the other way round for an inverse fill.
fn in_region(
    c: &Construction,
    value: Value,
    id: Id,
    conic: Option<&ConicData>,
    tr: &ViewTransform,
    p: (f64, f64),
) -> bool {
    // `checkIsOnFilling`: these have no inside, not even for an inverse fill.
    if conic.is_some_and(|d| matches!(d.ty, ConicType::SinglePoint | ConicType::DoubleLine)) {
        return false;
    }
    // The pointer and the four corners three pixels away on both axes.
    let inside = |q: (f64, f64)| {
        let (x, y) = tr.screen_to_world(q.0, q.1);
        match value {
            Value::Circle { cx, cy, r } => {
                let (rx, ry) = (r * tr.xscale(), r * tr.yscale());
                if !(rx > 0.0 && ry > 0.0) {
                    return false;
                }
                let (sx, sy) = tr.world_to_screen(cx, cy);
                let (dx, dy) = (q.0 - sx, q.1 - sy);
                (dx / rx) * (dx / rx) + (dy / ry) * (dy / ry) <= 1.0
            }
            _ => match conic {
                Some(d) if d.defined => conic_side(d, x, y),
                _ => false,
            },
        }
    };
    let neighbours = [
        p,
        (p.0 - 3.0, p.1 - 3.0),
        (p.0 + 3.0, p.1 - 3.0),
        (p.0 - 3.0, p.1 + 3.0),
        (p.0 + 3.0, p.1 + 3.0),
    ];
    let count = neighbours.iter().filter(|&&q| inside(q)).count();
    if inverse_fill(c, id) {
        count < 5
    } else {
        count > 0
    }
}

/// Whether the world point lies in the region of the conic
/// (`GeoConic.isInRegion`).
fn conic_side(d: &ConicData, x: f64, y: f64) -> bool {
    let [mx, my] = d.midpoint;
    let [e0, e1] = d.eigenvec;
    let [a, b] = d.half_axes;
    let (dx, dy) = (x - mx, y - my);
    let (u, v) = (dx * e0[0] + dy * e0[1], dx * e1[0] + dy * e1[1]);
    match d.ty {
        ConicType::Circle | ConicType::Ellipse => {
            a > 0.0 && b > 0.0 && (u / a) * (u / a) + (v / b) * (v / b) <= 1.0
        }
        ConicType::Hyperbola => a > 0.0 && b > 0.0 && (u / a) * (u / a) - (v / b) * (v / b) >= 1.0,
        ConicType::Parabola => v * v - 2.0 * d.p * u <= 0.0,
        _ => false,
    }
}

fn primitive_meets_square(
    value: Value,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    half_stroke: f64,
    reach: &Reach,
) -> bool {
    let to_screen = |x, y| tr.world_to_screen(x, y);
    match value {
        Value::Point { x, y } => {
            // `DrawPoint.hit`: r = max(pointSize, threshold + 12); the
            // window's points are never larger than that.
            let s = to_screen(x, y);
            let r = t + reach.point_min;
            point_hit(s, p, r)
        }
        v @ Value::Line { .. } => {
            let Some((a, b, k)) = v.unit_line() else {
                return false;
            };
            // Two points of the line, a unit apart, on the screen.
            let (x0, y0) = (-a * k, -b * k);
            let s0 = to_screen(x0, y0);
            let s1 = to_screen(x0 - b, y0 + a);
            line_meets_square(s0, s1, p, t)
        }
        Value::Segment { x1, y1, x2, y2 } => {
            segment_meets_square(to_screen(x1, y1), to_screen(x2, y2), p, t)
        }
        Value::Ray { x, y, a, b, .. } => {
            let len = a.hypot(b);
            if len == 0.0 {
                return false;
            }
            // A point far along the ray stands in for infinity: far on
            // the coarser axis, so it clears the area on both.
            let far = 1e7 / tr.xscale().min(tr.yscale()).max(1e-9);
            let end = to_screen(x + far * b / len, y - far * a / len);
            segment_meets_square(to_screen(x, y), end, p, t)
        }
        // `GeoConicND.setCircle` makes it a conic of one point
        Value::Circle { cx, cy, r } if r < 1e-8 => {
            point_hit(to_screen(cx, cy), p, t + reach.point_min)
        }
        Value::Circle { cx, cy, r } => {
            // The stroked outline (`DrawConic.hit`): the ring between the
            // outline half a stroke smaller and half a stroke larger meets
            // the square when the square's nearest point is inside the outer
            // one and its farthest corner outside the inner one. A circle
            // without a stroke has no outline to hit. With the scales apart
            // the circle is an ellipse on the screen, and the ring between
            // two ellipses is off by less than half the stroke.
            if half_stroke <= 0.0 {
                return false;
            }
            let s = to_screen(cx, cy);
            let (rx, ry) = (r * tr.xscale(), r * tr.yscale());
            let (dx, dy) = ((s.0 - p.0).abs(), (s.1 - p.1).abs());
            let near = |d: f64, r: f64| (d - t).max(0.0) / (r + half_stroke);
            let far = |d: f64, r: f64| (d + t) / (r - half_stroke);
            near(dx, rx).hypot(near(dy, ry)) <= 1.0
                && (rx <= half_stroke || ry <= half_stroke || far(dx, rx).hypot(far(dy, ry)) >= 1.0)
        }
        _ => false,
    }
}

/// The chords a cubic piece of a pen stroke is hit with.
const STROKE_STEPS: usize = 16;

/// `DrawConic.hit`: a conic of one point is hit like a point.
fn conic_hit(
    d: &ConicData,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    half_stroke: f64,
    reach: &Reach,
) -> bool {
    if d.defined && d.ty == ConicType::SinglePoint {
        let [x, y] = d.midpoint;
        return point_hit(tr.world_to_screen(x, y), p, t + reach.point_min);
    }
    conic_meets_square(d, tr, p, t, half_stroke)
}

/// The outline of a conic: lines are hit without their stroke, and a curve
/// without a stroke has no outline to hit.
fn conic_meets_square(
    d: &ConicData,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    half_stroke: f64,
) -> bool {
    if !d.defined {
        return false;
    }
    if d.ty.has_lines() {
        return conic_meets_box(d, tr, p, (t, t));
    }
    if half_stroke <= 0.0 {
        return false;
    }
    // The square rounded by the stroke: three boxes inside it, which the
    // rounded corners leave by less than a tenth of the stroke.
    let corner = half_stroke * std::f64::consts::FRAC_1_SQRT_2;
    [(half_stroke, 0.0), (corner, corner), (0.0, half_stroke)]
        .iter()
        .any(|&(w, h)| conic_meets_box(d, tr, p, (t + w, t + h)))
}

/// Whether a conic crosses the box of these half-widths, in pixels. Its
/// quadratic in its own coordinate system avoids cancellation from the
/// expanded world coefficients of a translated curve.
fn conic_meets_box(d: &ConicData, tr: &ViewTransform, p: (f64, f64), half: (f64, f64)) -> bool {
    let (x, y) = tr.screen_to_world(p.0, p.1);
    let [mx, my] = d.midpoint;
    let (hx, hy) = (half.0 / tr.xscale(), half.1 / tr.yscale());
    let [e0, e1] = d.eigenvec;
    let [a, b] = d.half_axes;
    let (dx, dy) = (x - mx, y - my);
    let (u2, v2, u1, constant) = match d.ty {
        ConicType::Circle | ConicType::Ellipse => {
            if dx.abs() > (a * e0[0]).abs() + (b * e1[0]).abs() + hx
                || dy.abs() > (a * e0[1]).abs() + (b * e1[1]).abs() + hy
            {
                return false;
            }
            (1.0 / a / a, 1.0 / b / b, 0.0, -1.0)
        }
        ConicType::Hyperbola => (1.0 / a / a, -1.0 / b / b, 0.0, -1.0),
        ConicType::Parabola => (0.0, 1.0, -2.0 * d.p, 0.0),
        ty if ty.has_lines() => {
            return d.lines.iter().any(|&[a, b, c]| {
                (a != 0.0 || b != 0.0)
                    && (a * x + b * y + c).abs() <= TIE * (hx * a.abs() + hy * b.abs())
            });
        }
        _ => return false,
    };
    let eigen = |x, y| (x * e0[0] + y * e0[1], x * e1[0] + y * e1[1]);
    let (u, v) = eigen(dx, dy);
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut include = |f: f64| {
        min = min.min(f);
        max = max.max(f);
    };
    let value = |u: f64, v: f64| (u2 * u + u1) * u + (v2 * v) * v + constant;
    // Along each side, the extrema occur at the corners or at the
    // stationary point of a one-variable quadratic.
    for (du, dv, h, eu, ev, k) in [
        (e0[0], e1[0], hx, e0[1], e1[1], hy),
        (e0[1], e1[1], hy, e0[0], e1[0], hx),
    ] {
        let q = (u2 * du) * du + (v2 * dv) * dv;
        for sign in [-1.0, 1.0] {
            let (u, v) = (u + sign * k * eu, v + sign * k * ev);
            include(value(u - h * du, v - h * dv));
            include(value(u + h * du, v + h * dv));
            let linear = (u2 * u + u1 / 2.0) * du + (v2 * v) * dv;
            let extremum = -linear / q;
            if extremum.abs() <= h {
                include(value(u + extremum * du, v + extremum * dv));
            }
        }
    }
    if matches!(d.ty, ConicType::Circle | ConicType::Ellipse) && dx.abs() <= hx && dy.abs() <= hy {
        include(constant);
    }
    min <= 0.0 && max >= 0.0
}

/// A point on a curved conic part, using its conic's parameter.
pub fn part_at(part: &ArcData, angle: f64) -> (f64, f64) {
    let [a, b] = part.conic.half_axes;
    let [e0, e1] = part.conic.eigenvec;
    let [x, y] = part.conic.midpoint;
    let (sin, cos) = angle.sin_cos();
    let (u, v) = (a * cos, b * sin);
    (x + u * e0[0] + v * e1[0], y + u * e0[1] + v * e1[1])
}

/// Parameters where the rim crosses a vertical (axis 0) or horizontal
/// (axis 1) line at `offset` from the centre.
pub fn part_axis_crossings(part: &ArcData, axis: usize, offset: f64) -> impl Iterator<Item = f64> {
    let [e0, e1] = part.conic.eigenvec;
    let [a, b] = part.conic.half_axes;
    let (a, b) = (a * e0[axis], b * e1[axis]);
    let r = a.hypot(b);
    let angles = (offset.abs() <= r && r > 0.0).then(|| {
        let base = b.atan2(a);
        let half = (offset / r).acos();
        [base - half, base + half]
    });
    let (start, extent) = (part.start, part.extent);
    angles.into_iter().flatten().filter_map(move |angle| {
        let t = (angle - start).rem_euclid(TAU);
        (t <= extent).then_some(start + t)
    })
}

/// Drawing and picking use the same prefix of a locus.
pub const MAX_CANVAS_LOCUS_SAMPLES: usize = 100_001;

pub fn canvas_locus_samples(points: &[LocusPoint]) -> &[LocusPoint] {
    &points[..points.len().min(MAX_CANVAS_LOCUS_SAMPLES)]
}

fn locus_meets_square(
    points: &[LocusPoint],
    to_screen: impl Fn(f64, f64) -> (f64, f64),
    p: (f64, f64),
    t: f64,
    half: f64,
) -> bool {
    let mut previous = None;
    for point in canvas_locus_samples(points) {
        if !point.x.is_finite() || !point.y.is_finite() {
            previous = None;
            continue;
        }
        let at = to_screen(point.x, point.y);
        let from = previous.filter(|_| point.line_to).unwrap_or(at);
        if stroke_meets_square(from, at, p, t, half) {
            return true;
        }
        previous = Some(at);
    }
    false
}

#[cfg(test)]
#[test]
fn canvas_remaining_locus_picking_stops_at_the_edge_limit() {
    let points: Vec<_> = (0..=MAX_CANVAS_LOCUS_SAMPLES)
        .map(|i| LocusPoint {
            x: i as f64 * 10.0,
            y: 0.0,
            line_to: true,
        })
        .collect();
    let end = (MAX_CANVAS_LOCUS_SAMPLES - 1) as f64 * 10.0;
    assert!(locus_meets_square(
        &points,
        |x, y| (x, y),
        (end - 5.0, 0.0),
        1.0,
        0.0
    ));
    assert!(!locus_meets_square(
        &points,
        |x, y| (x, y),
        (end + 5.0, 0.0),
        1.0,
        0.0
    ));
}

/// `DrawConicPart.hit` for a filled part: whether the square meets the
/// inside, that of an arc being closed by its chord.
fn part_region_meets_square(part: &ArcData, tr: &ViewTransform, p: (f64, f64), t: f64) -> bool {
    if !part.defined || !part.is_curved() {
        return false;
    }
    let end = |angle| {
        let (x, y) = part_at(part, angle);
        tr.world_to_screen(x, y)
    };
    curved_part_meets_square(part, tr, p, t, 0.0)
        || !part.sector
            && segment_meets_square(end(part.start), end(part.start + part.extent), p, t)
        || part_contains(part, tr.screen_to_world(p.0, p.1))
}

/// Whether the inside of a curved part holds a world point.
fn part_contains(part: &ArcData, (x, y): (f64, f64)) -> bool {
    let [mx, my] = part.conic.midpoint;
    let [[ux, uy], [vx, vy]] = part.conic.eigenvec;
    let [a, b] = part.conic.half_axes;
    let (x, y) = (x - mx, y - my);
    let u = (ux * x + uy * y) / a;
    let v = (vx * x + vy * y) / b;
    if part.sector {
        return u.hypot(v) < 1.0 && (v.atan2(u) - part.start).rem_euclid(TAU) < part.extent;
    }
    // on the arc's side of its chord
    let half = part.extent / 2.0;
    let (sin, cos) = (part.start + half).sin_cos();
    u.hypot(v) < 1.0 && u * cos + v * sin > half.cos()
}

/// `DrawConicPart.hit`: the segment or the rays of a degenerate part are hit
/// without their stroke, and a curved part without a stroke is not hit here.
fn part_meets_square(
    part: &ArcData,
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    half_stroke: f64,
) -> bool {
    if !part.defined {
        return false;
    }
    let screen = |(x, y)| tr.world_to_screen(x, y);
    if let Some([a, b]) = part.segment() {
        if part.positive {
            return segment_meets_square(screen(a), screen(b), p, t);
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        if length == 0.0 || !length.is_finite() {
            return false;
        }
        let far = 1e7 / (tr.xscale().min(tr.yscale()) * length);
        return segment_meets_square(screen(a), screen((a.0 - far * dx, a.1 - far * dy)), p, t)
            || segment_meets_square(screen(b), screen((b.0 + far * dx, b.1 + far * dy)), p, t);
    }
    part.is_curved()
        && half_stroke > 0.0
        && (part.sector || conic_meets_square(&part.conic, tr, p, t, half_stroke))
        && curved_part_meets_square(part, tr, p, t, half_stroke)
}

/// Whether the arc, or the arc and the two radii of a sector, crosses the
/// square.
fn curved_part_meets_square(
    part: &ArcData,
    tr: &ViewTransform,
    p: (f64, f64),
    threshold: f64,
    half: f64,
) -> bool {
    let t = threshold + half;
    let screen = |(x, y)| tr.world_to_screen(x, y);
    let start = screen(part_at(part, part.start));
    let end = screen(part_at(part, part.start + part.extent));
    let inside = |(x, y): (f64, f64)| (x - p.0).abs() <= t && (y - p.1).abs() <= t;
    if inside(start) || inside(end) {
        return true;
    }
    let [mx, my] = part.conic.midpoint;
    if part.sector {
        let center = screen((mx, my));
        if stroke_meets_square(center, start, p, threshold, half)
            || stroke_meets_square(center, end, p, threshold, half)
        {
            return true;
        }
    }
    // Intersections of the ellipse with each edge x = k or y = k satisfy
    // A cos(angle) + B sin(angle) = k, relative to the ellipse's centre.
    let (px, py) = tr.screen_to_world(p.0, p.1);
    let (hx, hy) = (t / tr.xscale(), t / tr.yscale());
    for (axis, d, other, h, other_h) in [(0, px - mx, py, hx, hy), (1, py - my, px, hy, hx)] {
        for k in [d - h, d + h] {
            if part_axis_crossings(part, axis, k).any(|angle| {
                let (x, y) = part_at(part, angle);
                let coordinate = if axis == 0 { y } else { x };
                (coordinate - other).abs() <= other_h
            }) {
                return true;
            }
        }
    }
    false
}

/// `DrawInequality.hit`: the region at the pointer or 4 px beside it.
fn region_hit(c: &Construction, id: Id, tr: &ViewTransform, p: (f64, f64)) -> Option<HitType> {
    [(0.0, 0.0), (-4.0, 0.0), (4.0, 0.0), (0.0, -4.0), (0.0, 4.0)]
        .into_iter()
        .any(|(dx, dy)| {
            let (x, y) = tr.screen_to_world(p.0 + dx, p.1 + dy);
            c.inequality_contains(id, x, y)
        })
        .then_some(HitType::Filling)
}

fn function_meets_square(
    tr: &ViewTransform,
    p: (f64, f64),
    t: f64,
    evaluate: impl Fn(f64) -> Option<f64>,
) -> bool {
    let (x, y) = tr.screen_to_world(p.0, p.1);
    let (hx, hy) = (TIE * t / tr.xscale(), TIE * t / tr.yscale());
    let eval = |x: f64| evaluate(x).map_or(f64::NAN, |v| v - y);
    let center = eval(x);
    let values = [eval(x - hx), center, eval(x + hx)];
    if values.iter().any(|v| v.abs() <= hy) {
        return true;
    }
    // the graph is on one side of the square there, or nowhere, and what it
    // does in between does not count (`DrawParametricCurve.hit`)
    if values.iter().all(|&v| v < -hy)
        || values.iter().all(|&v| v > hy)
        || !values.iter().any(|v| v.is_finite())
    {
        return false;
    }
    // Probe the small horizontal interval under the pointer. In a steep
    // crossing, bisect until an actual graph point is inside the square.
    // A jump or asymptote can straddle it without ever reaching it.
    for direction in [-1.0, 1.0] {
        let mut a = x;
        let mut fa = center;
        for fraction in [0.25, 0.5, 0.75, 1.0] {
            let b = x + direction * hx * fraction;
            let fb = eval(b);
            if fb.abs() <= hy {
                return true;
            }
            if fa.is_finite() && fb.is_finite() && fa.is_sign_positive() != fb.is_sign_positive() {
                let (mut l, mut r) = (a, b);
                for _ in 0..32 {
                    let m = f64::midpoint(l, r);
                    let fm = eval(m);
                    if fm.abs() <= hy {
                        return true;
                    }
                    if !fm.is_finite() || m == l || m == r {
                        break;
                    }
                    if fm.is_sign_positive() == fa.is_sign_positive() {
                        l = m;
                    } else {
                        r = m;
                    }
                }
            }
            (a, fa) = (b, fb);
        }
    }
    false
}

/// Work units of one curve hit: the samples of a plot, a few units each.
const CURVE_HIT_COST: usize = 16;

/// A piece of a curve this short, in pixels, may have no path of its own.
const SHORT_PIECE: f64 = 1e-3;

/// Work units of a function in a list, sampled around the pointer only.
const MEMBER_FUNCTION_COST: usize = 4;

/// [`half_stroke`] of a curve or locus: a filled one is tested without its
/// stroke (`DrawParametricCurve.hit`, `DrawLocus.hit`).
fn outline_stroke(c: &Construction, id: Id) -> f64 {
    if filled(c, id) {
        0.0
    } else {
        half_stroke(c, id)
    }
}

/// Whether the drawn paths of a curve, `half` wide on each side, meet the
/// square of half-width `t` around `p`; unless they are the whole curve, also
/// whether the samples do, joined where both are finite. A curve too short for
/// a path is drawn as a point, so its samples are joined too. A filled curve
/// is also hit where the square meets the inside of the samples, closed by the
/// chord between their ends (the drawn paths are cut at the view).
fn curve_hit(
    tr: &ViewTransform,
    p: (f64, f64),
    (t, half): (f64, f64),
    filled: bool,
    inverse: bool,
    (drawn, whole): (Vec<Path>, bool),
    samples: impl FnOnce(&mut dyn FnMut((f64, f64)) -> std::ops::ControlFlow<()>),
) -> Option<HitType> {
    use std::ops::ControlFlow;
    let meets = |a, b| stroke_meets_square(a, b, p, t, half);
    let mut met = drawn
        .iter()
        .any(|path| path.windows(2).any(|pair| meets(pair[0], pair[1])));
    let mut outline = Vec::new();
    let short = |a: (f64, f64), b: (f64, f64)| {
        drawn.is_empty() && (a.0 - b.0).hypot(a.1 - b.1) < SHORT_PIECE
    };
    if !met && (filled || !whole || drawn.is_empty()) {
        let mut previous: Option<(f64, f64)> = None;
        samples(&mut |(x, y)| {
            let at = (x.is_finite() && y.is_finite()).then(|| tr.world_to_screen(x, y));
            if let (Some(a), Some(b)) = (previous, at) {
                if (!whole || short(a, b)) && meets(a, b) {
                    met = true;
                    return ControlFlow::Break(());
                }
            }
            if filled {
                outline.extend(at);
            }
            previous = at;
            ControlFlow::Continue(())
        });
    }
    if met {
        return Some(HitType::Boundary);
    }
    if outline.is_empty() {
        // a member of a list that has only its drawn paths
        outline = drawn.concat();
    }
    let [first, .., last] = outline[..] else {
        return None;
    };
    (filled
        && outline.len() >= 3
        && (meets(last, first) || crate::shape::contains(&outline, p) != inverse))
        .then_some(HitType::Filling)
}

fn knob_hit(
    slider: geo_kernel::kernel::control::SliderGeometry,
    at: (f64, f64),
    threshold: f64,
) -> bool {
    let r = threshold + slider_blob_diameter(slider);
    let (dx, dy) = (at.0 - slider.knob.0, at.1 - slider.knob.1);
    dx.abs() < r && dx * dx + dy * dy <= r * r
}

fn slider_blob_diameter(slider: geo_kernel::kernel::control::SliderGeometry) -> f64 {
    (2.0 * (slider.radius - 0.5).trunc() + 1.0).max(5.0)
}

fn slider_track_hit(
    c: &Construction,
    id: Id,
    slider: geo_kernel::kernel::control::SliderGeometry,
    at: (f64, f64),
    threshold: f64,
) -> bool {
    let thickness = c.drawing_style(id).line_thickness.max(10);
    segment_meets_square(
        slider.start,
        slider.end,
        at,
        threshold + f64::from(thickness),
    )
}

/// DrawSlider.hitSliderNotBlob uses a larger, square exclusion zone to
/// decide what moves after the hit detector has picked the slider.
pub(crate) fn slider_track_grab(
    c: &Construction,
    id: Id,
    slider: geo_kernel::kernel::control::SliderGeometry,
    at: (f64, f64),
    threshold: f64,
) -> bool {
    let r = 3.0 * threshold + slider_blob_diameter(slider);
    ((at.0 - slider.knob.0).abs() > r || (at.1 - slider.knob.1).abs() > r)
        && slider_track_hit(c, id, slider, at, threshold)
}

/// The vertices of a polygon or polyline on the screen, `None` when one of
/// them is undefined.
pub fn screen_vertices(c: &Construction, id: Id, t: &ViewTransform) -> Option<Vec<(f64, f64)>> {
    let pts: Option<Vec<(f64, f64)>> = c
        .vertices(id)
        .map(|v| v.map(|(x, y)| t.world_to_screen(x, y)))
        .collect();
    pts.filter(|p| p.len() >= 2)
}

/// `DrawPolyLine` starts a new path after an undefined point. Only
/// consecutive vertices can witness a hit, even on a very long path.
fn polyline_hit(
    len: usize,
    vertex: impl Fn(usize) -> Option<(f64, f64)>,
    p: (f64, f64),
    (t, half): (f64, f64),
    work: &mut ShapeWork,
) -> bool {
    if work.left == 0 {
        work.refused = true;
        return false;
    }
    work.left -= 1;
    let read = |i| vertex(i).filter(|(x, y)| x.is_finite() && y.is_finite());
    let mut start = 0;
    let mut count = len;
    if len > work.left {
        // Find a promising neighbourhood with a few evenly spaced probes.
        // Leave room for other objects and the larger touch retry. The
        // probes only choose where to start, never join distant vertices.
        let allowance = work.left.min(SHAPE_HIT_WORK / 4);
        let probes = (allowance / 4).min(65);
        if probes < 2 {
            work.refused = true;
            return false;
        }
        work.left -= probes;
        count = allowance - probes;
        let distance = |i| read(i).map_or(f64::INFINITY, |(x, y)| (x - p.0).hypot(y - p.1));
        let mut nearest = 0;
        let mut best = f64::INFINITY;
        for k in 0..probes {
            let i = k * (len - 1) / (probes - 1);
            let d = distance(i);
            if d < best {
                best = d;
                nearest = i;
            }
        }
        // On very long runs the final window can fit between two probes.
        // Halve their spacing around the best vertex until the windows
        // overlap. Each refinement replaces two reads from the final scan.
        let mut spacing = (len - 1).div_ceil(probes - 1);
        while spacing >= count - 1 && count >= 4 {
            spacing = spacing.div_ceil(2);
            work.left -= 2;
            count -= 2;
            for i in [
                nearest.saturating_sub(spacing),
                (nearest + spacing).min(len - 1),
            ] {
                let d = distance(i);
                if d < best {
                    best = d;
                    nearest = i;
                }
            }
        }
        start = nearest.saturating_sub(count / 2).min(len - count);
    }
    let mut previous = None;
    for i in start..start + count {
        work.left -= 1;
        let current = read(i);
        if let (Some(a), Some(b)) = (previous, current) {
            if stroke_meets_square(a, b, p, t, half) {
                return true;
            }
        }
        previous = current;
    }
    work.refused |= count < len;
    false
}

fn hit_vertices(
    c: &Construction,
    id: Id,
    t: &ViewTransform,
    work: &mut ShapeWork,
) -> Option<Vec<(f64, f64)>> {
    let Some(vertices) = c.vertices_with_work(id, &mut work.left) else {
        work.refused = true;
        return None;
    };
    let points: Option<Vec<_>> = vertices
        .map(|v| v.map(|(x, y)| t.world_to_screen(x, y)))
        .collect();
    points.filter(|pts| pts.len() >= 2)
}

/// `GeoClass` drawing priorities (higher is drawn on top), used by
/// `DefaultGeoPriorityComparator`.
pub(crate) fn polygon_boundary(
    c: &Construction,
    id: Id,
    t: &ViewTransform,
    pos: (f64, f64),
    reach: &Reach,
) -> bool {
    let Some(points) = hit_vertices(c, id, t, &mut ShapeWork::new()) else {
        return false;
    };
    let mut pairs = points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1));
    pairs.any(|(a, b)| segment_meets_square(a, b, pos, reach.threshold))
}

/// Whether `id` is drawn as a slider: a number, or a free angle with an
/// interval.
pub fn is_slider(c: &Construction, id: Id) -> bool {
    match c.kind(id) {
        Kind::Number => c.slider_interval(id).is_some(),
        Kind::Angle => c.is_free_scalar(id) && c.slider_interval(id).is_some(),
        _ => false,
    }
}

fn type_priority(kind: Kind) -> u8 {
    match kind {
        Kind::Text => 150,
        Kind::Point => 140,
        Kind::Locus => 130,
        Kind::Vector => 120,
        Kind::Segment | Kind::Ray => 110,
        Kind::FunctionNVar => 102,
        Kind::Line => 100,
        Kind::Function | Kind::Curve => 90,
        Kind::PieChart => 80,
        Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector => 70,
        Kind::ImplicitCurve => 60,
        Kind::PolyLine => 51,
        Kind::Polygon => 50,
        Kind::Angle => 49,
        _ => 0,
    }
}

/// What `pick` keeps of the hits while it streams over the objects.
#[derive(Default)]
struct Choice {
    points: u32,
    /// The free point made last, and the point made first.
    last_free: Option<Id>,
    first_point: Option<Id>,
    /// Hits that are neither points nor polygons, and polygons.
    others: u32,
    polygons: u32,
    the_other: Option<Id>,
    the_polygon: Option<Id>,
    /// The segment made first.
    first_segment: Option<Id>,
    /// The object drawn on top among the others, and among the polygons.
    top_knob: Option<Id>,
    top: Option<(u8, u8)>,
    top_other: Option<((HitType, u8, usize), Id)>,
    top_polygon: Option<((HitType, u8, usize), Id)>,
    /// How the selected object was hit, if it was.
    selected: Option<Kind>,
}

impl Choice {
    fn add(&mut self, c: &Construction, id: Id, index: usize, how: HitType, selected: bool) {
        let kind = c.kind(id);
        // HitDetector keeps the highest layer. Hits.getTopHits then
        // selects one group before chooseGeo looks for a segment.
        let group = match kind {
            Kind::Point => 4,
            Kind::InputBox => 3,
            Kind::Text => 2,
            Kind::Number | Kind::Angle => 1,
            _ => 0,
        };
        let priority = (c.drawing_style(id).layer, group);
        if self.top.is_some_and(|top| priority < top) {
            return;
        }
        if self.top != Some(priority) {
            *self = Self {
                top: Some(priority),
                ..Self::default()
            };
        }
        if selected {
            self.selected = Some(kind);
        }
        if how == HitType::SliderKnob && self.top_knob.is_none_or(|old| id > old) {
            self.top_knob = Some(id);
        }
        let key = (how, type_priority(kind), index);
        match kind {
            Kind::Point => {
                self.points += 1;
                self.first_point.get_or_insert(id);
                if c.def(id).is_free() {
                    self.last_free = Some(id);
                }
            }
            Kind::Polygon => {
                self.polygons += 1;
                self.the_polygon = Some(id);
                if self.top_polygon.is_none_or(|(k, _)| key > k) {
                    self.top_polygon = Some((key, id));
                }
            }
            _ => {
                self.others += 1;
                self.the_other = Some(id);
                if kind == Kind::Segment {
                    self.first_segment.get_or_insert(id);
                }
                if self.top_other.is_none_or(|(k, _)| key > k) {
                    self.top_other = Some((key, id));
                }
            }
        }
    }

    fn hits(&self) -> bool {
        self.points + self.others + self.polygons > 0
    }

    /// `handleMousePressedForMoveMode`: the top hits (only the points when a
    /// point is hit, `Hits.getTopHits`), without the polygons when anything
    /// else is left (`removePolygonsIfNotOnlyCS2D`); the selected object if
    /// it is among them; else `chooseGeo`. The candidates are in the top layer.
    fn choose(&self, selected: Option<Id>) -> Option<Id> {
        let kept = |k: Kind| -> bool {
            if self.points > 0 {
                k == Kind::Point
            } else if self.others > 0 {
                k != Kind::Polygon
            } else {
                k == Kind::Polygon
            }
        };
        if let (Some(id), Some(k)) = (selected, self.selected) {
            if kept(k) {
                return Some(id);
            }
        }
        if self.points > 0 {
            // A free point (the one made last), else a single point, else
            // the point made first (`chooseGeo` returns `retIndex`, the
            // lowest construction index, though its comment says the
            // most recent).
            return self.last_free.or(self.first_point);
        }
        if let Some(knob) = self.top_knob {
            return Some(knob);
        }
        if self.others > 0 {
            if self.others == 1 {
                return self.the_other;
            }
            // Segments first: in one layer, the one made first.
            return self.first_segment.or(self.top_other.map(|(_, id)| id));
        }
        if self.polygons == 1 {
            return self.the_polygon;
        }
        self.top_polygon.map(|(_, id)| id)
    }
}

/// The object a press at `(sx, sy)` takes hold of, among those `accept`
/// allows; `selected` is the selected object (kept when it is hit).
pub fn pick(
    c: &Construction,
    t: &ViewTransform,
    position: (f64, f64),
    reach: &Reach,
    selected: Option<Id>,
    accept: impl Fn(Id) -> bool,
) -> Option<Id> {
    pick_with_text(c, t, position, reach, selected, None, accept)
}

/// Includes a hit on a painted text rectangle alongside geometric hits.
pub fn pick_with_text(
    c: &Construction,
    t: &ViewTransform,
    position: (f64, f64),
    reach: &Reach,
    selected: Option<Id>,
    text: Option<Id>,
    accept: impl Fn(Id) -> bool,
) -> Option<Id> {
    let mut shape_work = ShapeWork::new();
    let mut list_items_left = geo_kernel::expr::MAX_PASS_CANVAS_LIST_ITEMS;
    let mut pass = |threshold: f64| {
        let mut choice = Choice::default();
        if let Some(id) = text {
            choice.add(c, id, id.index(), HitType::Filling, Some(id) == selected);
        }
        for (index, id) in c.ids().enumerate() {
            if c.kind(id) == Kind::Text || !accept(id) {
                continue;
            }
            if let Some(how) = hit_with_work(
                c,
                id,
                t,
                position,
                threshold,
                reach,
                (&mut list_items_left, &mut shape_work),
            ) {
                choice.add(c, id, index, how, Some(id) == selected);
            }
        }
        choice
    };
    let mut choice = pass(reach.threshold);
    if let (false, Some(retry)) = (choice.hits(), reach.retry) {
        choice = pass(retry);
    }
    choice.choose(selected)
}

/// Every object among those `accept` allows that a press at `(sx, sy)`
/// hits, in construction order (`EuclidianView.setHits`: the square of the
/// threshold, then the finger's larger one when it hits nothing). Made for
/// one press, not for every frame: it allocates.
pub fn hits(
    c: &Construction,
    t: &ViewTransform,
    (sx, sy): (f64, f64),
    reach: &Reach,
    accept: impl Fn(Id) -> bool,
) -> Vec<Id> {
    let mut shape_work = ShapeWork::new();
    let mut list_items_left = geo_kernel::expr::MAX_PASS_CANVAS_LIST_ITEMS;
    let mut pass = |threshold: f64| -> Vec<Id> {
        c.ids()
            .filter(|&id| {
                accept(id)
                    && hit_with_work(
                        c,
                        id,
                        t,
                        (sx, sy),
                        threshold,
                        reach,
                        (&mut list_items_left, &mut shape_work),
                    )
                    .is_some()
            })
            .collect()
    };
    let found = pass(reach.threshold);
    match reach.retry {
        Some(retry) if found.is_empty() => pass(retry),
        _ => found,
    }
}

/// The objects among those `accept` allows that the square of
/// `reach.threshold` alone meets, and how, in construction order, and
/// whether one was too large to be read whole.
pub(crate) fn hits_with_type(
    c: &Construction,
    t: &ViewTransform,
    position: (f64, f64),
    reach: &Reach,
    accept: impl Fn(Id) -> bool,
) -> (Vec<(Id, HitType)>, bool) {
    let mut shape_work = ShapeWork::new();
    shape_work.require_whole = true;
    let mut list_items_left = geo_kernel::expr::MAX_PASS_CANVAS_LIST_ITEMS;
    let mut found = Vec::new();
    for id in c.ids().filter(|&id| accept(id)) {
        let how = hit_with_work(
            c,
            id,
            t,
            position,
            reach.threshold,
            reach,
            (&mut list_items_left, &mut shape_work),
        );
        found.extend(how.map(|how| (id, how)));
    }
    (found, shape_work.refused)
}

#[cfg(test)]
mod drawn_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use geo_kernel::svg::View;

    /// 100 x 100 px area showing the square [-5, 5]^2: 10 px per unit.
    fn setup() -> (Construction, ViewTransform) {
        let c = geo_kernel::script::load(
            "A = (0, 0)\nB = (4, 0)\nf = Line(A, B)\nk = Circle(A, B)\ns = Segment(A, B)\nN = 3\n",
        )
        .unwrap();
        let t = ViewTransform::new(
            View {
                xmin: -5.0,
                ymin: -5.0,
                xmax: 5.0,
                ymax: 5.0,
            },
            100.0,
            100.0,
        );
        (c, t)
    }

    #[test]
    fn a_turtle_is_hit_on_its_path() {
        use geo_kernel::kernel::turtle::{TurtleCommand, MAX_TURTLE_COMMANDS};
        let (_, t) = setup();
        let mut c = geo_kernel::script::load("T = Turtle()").unwrap();
        let id = c.id("T").unwrap();
        c.command_turtle(id, TurtleCommand::Forward(3.0)).unwrap();
        let at = |c: &Construction, p| hit(c, id, &t, p, 3.0, &mouse());
        // nothing is played yet
        assert_eq!(at(&c, (60.0, 50.0)), None);
        c.set_animation_running(true);
        for _ in 0..40 {
            c.animate(10.0);
        }
        assert_eq!(at(&c, (60.0, 50.0)), Some(HitType::Boundary));
        assert_eq!(at(&c, (60.0, 60.0)), None);
        // the longest path still has an answer
        while c.command_turtle(id, TurtleCommand::Pen(true)).unwrap() {}
        c.animate(10.0);
        assert!(c.turtle(id).unwrap().steps().len() >= MAX_TURTLE_COMMANDS);
        assert_eq!(at(&c, (60.0, 50.0)), Some(HitType::Boundary));
    }

    fn label(c: &Construction, id: Option<Id>) -> Option<String> {
        id.map(|i| c.label(i).to_owned())
    }

    fn mouse() -> Reach {
        Reach::of(&Metrics::desktop(), false)
    }

    fn touch() -> Reach {
        Reach::of(&Metrics::touch(), true)
    }

    fn only<'a>(c: &'a Construction, name: &'a str) -> impl Fn(Id) -> bool + 'a {
        move |id| c.label(id) == name
    }

    #[test]
    fn picking_caps_polygon_and_polyline_preparation() {
        for command in ["Polygon", "PolyLine"] {
            let c = geo_kernel::script::load(&format!(
                "L = Sequence((k, k^2), k, 1, 4097)\np = {command}(L)"
            ))
            .unwrap();
            let (_, t) = setup();
            let pos = t.world_to_screen(1.0, 1.0);
            let reach = Reach::square(5.0);
            let polygon = c.id("p").unwrap();
            assert_eq!(
                hits_with_type(&c, &t, pos, &reach, |id| id == polygon),
                (Vec::new(), true),
                "{command}"
            );
            let expected = (command == "PolyLine").then_some(polygon);
            assert_eq!(
                pick(&c, &t, pos, &reach, None, |id| id == polygon),
                expected
            );
            assert_eq!(
                hits(&c, &t, pos, &reach, |id| id == polygon),
                expected.as_slice()
            );
        }
    }

    #[test]
    fn long_polyline_picks_real_edges_across_the_path_after_an_edit() {
        let mut c =
            geo_kernel::script::load("n = 0\np = PolyLine(Sequence((k/7000,n),k,1,7000))").unwrap();
        let id = c.id("p").unwrap();
        let (_, t) = setup();
        let reach = Reach::square(0.00001);
        let check = |c: &Construction, y| {
            for i in [1, 847, 3499, 4142, 6789, 6999] {
                let pos = t.world_to_screen((f64::from(i) + 0.5) / 7000.0, y);
                assert_eq!(
                    hit(c, id, &t, pos, reach.threshold, &reach),
                    Some(HitType::Boundary),
                    "edge {i}"
                );
                assert_eq!(pick(c, &t, pos, &reach, None, only(c, "p")), Some(id));
                assert_eq!(hits(c, &t, pos, &reach, only(c, "p")), [id]);
            }
        };
        check(&c, 0.0);
        geo_kernel::script::exec(&mut c, "n = 2").unwrap();
        check(&c, 2.0);
        assert!(hit(&c, id, &t, t.world_to_screen(0.5, 0.0), 3., &mouse()).is_none());
    }

    #[test]
    fn long_straight_runs_are_pickable_halfway_between_coarse_probes() {
        for len in [65_537, 1_000_000] {
            for k in [0, 1, 31, 62, 63] {
                let x = (k as f64 + 0.5) * (len - 1) as f64 / 64.0;
                let reads = std::cell::Cell::new(0);
                let mut work = ShapeWork::new();
                let at = |i| {
                    reads.set(reads.get() + 1);
                    Some((i as f64, 0.))
                };
                assert!(
                    polyline_hit(len, at, (x, 0.), (0.01, 0.), &mut work),
                    "{len} {k}"
                );
                assert!(reads.get() <= SHAPE_HIT_WORK / 4);
                assert_eq!(SHAPE_HIT_WORK - work.left, reads.get() + 1);
            }
        }
    }

    #[test]
    fn polyline_probes_never_bridge_gaps_and_charge_the_shared_allowance() {
        let mut work = ShapeWork::new();
        let reads = std::cell::Cell::new(0);
        let at = |i| {
            reads.set(reads.get() + 1);
            // The samples on opposite sides of the break must not become
            // a diagonal across the pointer.
            match i {
                5000 => None,
                0..5000 => Some((-10., 0.)),
                _ => Some((10., 0.)),
            }
        };
        for _ in 0..10 {
            assert!(!polyline_hit(10001, at, (0., 0.), (1., 0.), &mut work));
        }
        assert!(work.refused);
        assert!(reads.get() <= SHAPE_HIT_WORK);
        let mut work = ShapeWork::new();
        assert!(!polyline_hit(
            3,
            |i| at(i + 4999),
            (0., 0.),
            (1., 0.),
            &mut work
        ));
        assert!(!work.refused);
        assert!(polyline_hit(
            4,
            |i| [None, Some((-2., 0.)), Some((2., 0.)), None][i],
            (0., 0.),
            (1., 0.),
            &mut work
        ));
    }

    #[test]
    fn an_angle_hits_the_square_or_sector_instead_of_its_bounding_box() {
        let (mut c, t) = setup();
        let script = geo_kernel::script::exec;
        script(&mut c, "C = (0, 4)").unwrap();
        let right = script(&mut c, "right = Angle(B, A, C)").unwrap().unwrap();
        let reflex = script(&mut c, "reflex = Angle(C, A, B)").unwrap().unwrap();
        let (x, y) = t.world_to_screen(0.0, 0.0);
        let test = |id, dx, dy| hit(&c, id, &t, (x + dx, y + dy), 3.0, &mouse());
        assert_eq!(test(right, 10.0, -10.0), Some(HitType::Filling));
        assert_eq!(test(right, 16.0, -1.0), None);
        assert_eq!(test(reflex, 10.0, -10.0), None);
        assert_eq!(test(reflex, 10.0, 10.0), Some(HitType::Filling));
    }

    #[test]
    fn a_point_wins_over_curves_through_it() {
        let (c, t) = setup();
        let (sx, sy) = t.world_to_screen(0.0, 0.0);
        let id = pick(&c, &t, (sx + 2.0, sy), &mouse(), None, |_| true);
        assert_eq!(label(&c, id).as_deref(), Some("A"));
    }

    /// `DrawPoint.hit`: r = 3 + 12 = 15 for the mouse, `abs(dx) < r`.
    #[test]
    fn a_point_is_hit_within_the_selection_radius() {
        let (c, t) = setup();
        let (sx, sy) = t.world_to_screen(0.0, 0.0);
        let at = |dx: f64, dy: f64, reach: &Reach| {
            pick(&c, &t, (sx + dx, sy + dy), reach, None, only(&c, "A")).is_some()
        };
        assert!(at(-14.0, 0.0, &mouse()) && !at(-15.0, 0.0, &mouse()));
        assert!(at(0.0, -15.0, &mouse()) && !at(0.0, -15.5, &mouse()));
        // A finger: 9 + 12, then the retry at 27 + 12.
        assert!(at(-38.0, 0.0, &touch()) && !at(-39.0, 0.0, &touch()));
    }

    /// `Line2D.intersects` with the square of half-width 3 (mouse) or 9
    /// then 27 (touch).
    #[test]
    fn curves_are_hit_within_the_square() {
        let (c, t) = setup();
        // Above the line f (y = 0) between A and B.
        let (sx, sy) = t.world_to_screen(2.0, 0.0);
        let line = |dy: f64, reach: &Reach| {
            pick(&c, &t, (sx, sy + dy), reach, None, only(&c, "f")).is_some()
        };
        assert!(line(-3.0, &mouse()) && !line(-4.0, &mouse()));
        assert!(line(-27.0, &touch()) && !line(-28.0, &touch()));
        // The circle of radius 4 around the origin: its outline is 2.5 wide.
        let (cx, cy) = t.world_to_screen(0.0, 4.0);
        let circle = |dy: f64| pick(&c, &t, (cx, cy + dy), &mouse(), None, only(&c, "k"));
        assert!(circle(-4.0).is_some() && circle(4.0).is_some());
        assert!(circle(-4.5).is_none() && circle(4.5).is_none());
    }

    /// The stroke of the hit area is half as wide as the thickness; lines
    /// and functions are hit without it.
    #[test]
    fn a_thicker_outline_is_hit_from_farther_away() {
        const LOCUS: &str = "A = (4, 0)\nB = (0, 0)\nc = Circle(B, A)\nM = Point(c)\n\
            P = Midpoint(B, M)\nk = Locus(P, M)";
        // The script of `k`, a point on its horizontal top and whether the
        // stroke counts.
        for (script, at, stroked) in [
            ("k: x^2 + y^2 = 4", (0.0, 2.0), true),
            ("k: x^2 + 4 y^2 = 4", (0.0, 1.0), true),
            ("k = CircularArc((0, 0), (2, 0), (-2, 0))", (0.0, 2.0), true),
            (
                "k = Sequence(Circle((0, 0), 2 n), n, 1, 1)",
                (0.0, 2.0),
                true,
            ),
            ("k: x^4 + y^4 = 16", (0.0, 2.0), true),
            ("k = Curve(2 cos(t), 2 sin(t), t, 0, 3)", (0.0, 2.0), true),
            ("k = PolyLine((-2, 1), (2, 1), (2, 3))", (0.0, 1.0), true),
            (
                "k = Sequence(PolyLine((-2, 1), (2, 1), (2, 3)), n, 1, 1)",
                (0.0, 1.0),
                true,
            ),
            ("k = PenStroke((-2, 1), (0, 1), (2, 1))", (0.0, 1.0), true),
            (LOCUS, (0.0, 2.0), true),
            ("k: y^2 = 0 x + 1", (0.0, 1.0), false),
            ("k = Segment((-2, 1), (2, 1))", (0.0, 1.0), false),
            ("k(x) = 1", (0.0, 1.0), false),
            ("k = {Segment((-2, 1), (2, 1))}", (0.0, 1.0), false),
        ] {
            let mut c = geo_kernel::script::load(script).unwrap();
            let view = geo_kernel::svg::View {
                xmin: -4.0,
                ymin: -4.0,
                xmax: 4.0,
                ymax: 4.0,
            };
            let t = ViewTransform::new(view, 400.0, 400.0);
            let k = c.id("k").unwrap();
            let (sx, sy) = t.world_to_screen(at.0, at.1);
            for thickness in [0, 1, 5, 13] {
                let mut style = c.drawing_style(k);
                style.line_thickness = thickness;
                c.set_drawing_style(k, style);
                let hit = |dy: f64| hit(&c, k, &t, (sx, sy - dy), 3.0, &mouse()).is_some();
                let half = if stroked {
                    f64::from(thickness) / 4.0
                } else {
                    0.0
                };
                // a curve or polyline has a stroked shape of any width
                let shown = !stroked
                    || thickness > 0
                    || script.contains("Curve(")
                    || script.contains("PolyLine(");
                assert_eq!(hit(2.9 + half), shown, "{script}, thickness {thickness}");
                assert!(!hit(3.1 + half), "{script}, thickness {thickness}");
            }
        }
    }

    /// A filled arc is hit on its side of its chord, a filled sector between
    /// its radii.
    #[test]
    fn a_filled_long_arc_is_hit_up_to_its_chord() {
        // three quarters of a turn; the chord runs from (2, 0) to (0, -2)
        let mut c = geo_kernel::script::load(
            "k = CircularArc((0, 0), (2, 0), (0, -2))\ns = CircularSector((0, 0), (2, 0), (0, -2))",
        )
        .unwrap();
        let view = geo_kernel::svg::View {
            xmin: -4.0,
            ymin: -4.0,
            xmax: 4.0,
            ymax: 4.0,
        };
        let t = ViewTransform::new(view, 400.0, 400.0);
        for (name, inside, outside) in [
            ("k", (0.7, -0.7), (1.2, -1.2)),
            ("s", (-0.7, 0.7), (0.7, -0.7)),
        ] {
            let id = c.id(name).unwrap();
            let mut look = c.appearance(id).clone();
            look.fill_opacity = Some(0.5);
            c.set_appearance(id, look).unwrap();
            let hit = |(x, y)| hit(&c, id, &t, t.world_to_screen(x, y), 3.0, &mouse());
            assert_eq!(hit(inside), Some(HitType::Filling), "{name}");
            assert_eq!(hit(outside), None, "{name}");
        }
    }

    #[test]
    fn segments_end_at_their_end_points() {
        let (c, t) = setup();
        let (sx, sy) = t.world_to_screen(4.0, 0.0);
        let beyond = pick(&c, &t, (sx + 4.0, sy), &mouse(), None, only(&c, "s"));
        assert_eq!(beyond, None);
        let near = pick(&c, &t, (sx + 3.0, sy), &mouse(), None, only(&c, "s"));
        assert_eq!(label(&c, near).as_deref(), Some("s"));
    }

    #[test]
    fn accept_filters_and_numbers_are_never_hit() {
        let (c, t) = setup();
        let (sx, sy) = t.world_to_screen(0.0, 0.0);
        assert_eq!(pick(&c, &t, (sx, sy), &mouse(), None, |_| false), None);
        assert_eq!(pick(&c, &t, (sx, sy), &mouse(), None, only(&c, "N")), None);
    }

    /// Was `the_nearest_curve_wins`: `chooseGeo` does not measure distances.
    /// Of a line and a circle both hit, the line is drawn on top
    /// (`GeoClass` priorities), and a segment wins over both.
    #[test]
    fn a_segment_then_the_object_drawn_on_top_wins() {
        let (c, t) = setup();
        let (sx, sy) = t.world_to_screen(-4.0, 0.0);
        let pick_of = |names: &[&str]| {
            label(
                &c,
                pick(&c, &t, (sx, sy + 1.0), &mouse(), None, |id| {
                    names.contains(&c.label(id))
                }),
            )
        };
        assert_eq!(pick_of(&["f", "k"]).as_deref(), Some("f"));
        let (sx, sy) = t.world_to_screen(2.0, 0.0);
        let id = pick(&c, &t, (sx, sy), &mouse(), None, |id| {
            matches!(c.label(id), "f" | "s")
        });
        assert_eq!(label(&c, id).as_deref(), Some("s"));
    }

    /// `chooseGeo`: of several free points, the one made last; of
    /// dependent points only, the one made first.
    #[test]
    fn of_several_points_the_free_one_made_last_wins() {
        let c = geo_kernel::script::load(
            "A = (0, 0)\nB = (0.1, 0)\nC = (4, 0)\nM = Midpoint(A, C)\nN = Midpoint(A, C)\n",
        )
        .unwrap();
        let (_, t) = setup();
        let (sx, sy) = t.world_to_screen(0.0, 0.0);
        let id = pick(&c, &t, (sx, sy), &mouse(), None, |_| true);
        assert_eq!(label(&c, id).as_deref(), Some("B"), "not the nearest, A");
        let (mx, my) = t.world_to_screen(2.0, 0.0);
        let id = pick(&c, &t, (mx, my), &mouse(), None, |id| c.label(id) != "C");
        assert_eq!(label(&c, id).as_deref(), Some("M"));
        // The selected object stays chosen while it is hit.
        let id = pick(&c, &t, (sx, sy), &mouse(), c.id("A"), |_| true);
        assert_eq!(label(&c, id).as_deref(), Some("A"));
    }

    /// `DrawConic.hit`: an unfilled circle's inside is not hit;
    /// `DrawPolygon.hit`: a filled polygon's inside is; a polygon is
    /// dropped when anything else is hit (`removePolygonsIfNotOnlyCS2D`).
    #[test]
    fn fillings_count_only_for_polygons_and_lose_to_anything_else() {
        let c = geo_kernel::script::load(
            "A = (-3, -3)\nB = (3, -3)\nC = (0, 3)\nq = Polygon(A, B, C)\nO = (-4, 4)\nr = 3\nk = Circle(O, r)\n",
        )
        .unwrap();
        let (_, t) = setup();
        let centre = t.world_to_screen(0.0, -0.5);
        let id = pick(&c, &t, centre, &mouse(), None, |_| true);
        assert_eq!(label(&c, id).as_deref(), Some("q"));
        let outside = t.world_to_screen(4.0, 4.0);
        assert_eq!(pick(&c, &t, outside, &mouse(), None, |_| true), None);
        // Inside the circle, away from its centre point: nothing.
        let inside_circle = t.world_to_screen(-4.0, 2.0);
        assert_eq!(pick(&c, &t, inside_circle, &mouse(), None, |_| true), None);
        let on_circle = t.world_to_screen(-4.0, 1.0);
        let id = pick(&c, &t, on_circle, &mouse(), None, |_| true);
        assert_eq!(label(&c, id).as_deref(), Some("k"));
    }

    #[test]
    fn a_finger_retries_with_a_larger_square_only_when_nothing_is_hit() {
        let (c, t) = setup();
        let (sx, sy) = t.world_to_screen(2.0, 0.0);
        // 20 px above f: beyond 9, within 27.
        let id = pick(&c, &t, (sx, sy - 20.0), &touch(), None, only(&c, "f"));
        assert_eq!(label(&c, id).as_deref(), Some("f"));
        assert_eq!(
            pick(&c, &t, (sx, sy - 20.0), &mouse(), None, only(&c, "f")),
            None
        );
    }

    /// `removePolygonsIfNotOnlyCS2D`: a press on a polygon's side hits the
    /// polygon and its side (a segment); the polygon is dropped and the side
    /// chosen, and a line across the inside wins over the filling. Fails if
    /// the polygon is kept among other hits.
    #[test]
    fn a_polygon_is_dropped_when_anything_else_is_hit() {
        let c = geo_kernel::script::load(
            "A = (-3, -3)\nB = (3, -3)\nC = (0, 3)\nq = Polygon(A, B, C)\nD = (-4, 0)\nE = (4, 0)\nf = Line(D, E)\n",
        )
        .unwrap();
        let (_, t) = setup();
        let side = t.world_to_screen(1.0, -3.0);
        let id = pick(&c, &t, side, &mouse(), None, |_| true);
        let kind = id.map(|id| c.kind(id));
        assert_eq!(kind, Some(Kind::Segment), "{:?}", label(&c, id));
        let on_line = t.world_to_screen(0.5, 0.0);
        let id = pick(&c, &t, on_line, &mouse(), None, |_| true);
        assert_eq!(label(&c, id).as_deref(), Some("f"));
        // Alone, the polygon is hit through its filling and on its side.
        let q = |pos| label(&c, pick(&c, &t, pos, &mouse(), None, only(&c, "q")));
        assert_eq!(q(side).as_deref(), Some("q"));
        assert_eq!(q(on_line).as_deref(), Some("q"));
    }

    /// `chooseGeo`: a free point wins over a dependent point at the same
    /// place, even when the free one was made first. Fails if the point
    /// made last wins whether it is free or not.
    #[test]
    fn a_free_point_wins_over_a_dependent_point_on_it() {
        let c =
            geo_kernel::script::load("P = (2, 0)\nA = (0, 0)\nB = (4, 0)\nM = Midpoint(A, B)\n")
                .unwrap();
        let (_, t) = setup();
        let at = t.world_to_screen(2.0, 0.0);
        let id = pick(&c, &t, at, &mouse(), None, |_| true);
        assert_eq!(label(&c, id).as_deref(), Some("P"));
    }

    /// `chooseGeo` takes a segment before the type priority: a vector is
    /// drawn above a segment (`GeoClass` 120 against 110), yet the segment
    /// wins, whichever was made first. Fails if the type priority decides.
    #[test]
    fn a_segment_wins_over_a_vector_drawn_above_it() {
        for script in [
            "A = (0, 0)\nB = (4, 0)\ns = Segment(A, B)\nu = Vector(A, B)\n",
            "A = (0, 0)\nB = (4, 0)\nu = Vector(A, B)\ns = Segment(A, B)\n",
        ] {
            let c = geo_kernel::script::load(script).unwrap();
            let (_, t) = setup();
            let at = t.world_to_screen(2.0, 0.0);
            let both = |id: Id| matches!(c.label(id), "s" | "u");
            assert_eq!(
                label(
                    &c,
                    pick(&c, &t, at, &mouse(), None, |id| c.label(id) == "u")
                )
                .as_deref(),
                Some("u"),
                "the vector is hit"
            );
            let id = pick(&c, &t, at, &mouse(), None, both);
            assert_eq!(label(&c, id).as_deref(), Some("s"), "{script}");
        }
    }

    /// The finger's retry runs only when the first square hit nothing: a
    /// line 5 px away is hit at once, so a point 30 px away (within the
    /// retry's 27 + 12, beyond the first 9 + 12) is not tried, though a
    /// point would win. Fails if the retry always runs.
    #[test]
    fn a_finger_does_not_retry_when_something_is_hit() {
        let (c, t) = setup();
        let (sx, sy) = t.world_to_screen(0.0, 0.0);
        let near = |id: Id| matches!(c.label(id), "A" | "f");
        let id = pick(&c, &t, (sx + 30.0, sy - 5.0), &touch(), None, near);
        assert_eq!(label(&c, id).as_deref(), Some("f"));
        // Away from the line, the retry finds the point.
        let id = pick(&c, &t, (sx + 30.0, sy - 12.0), &touch(), None, near);
        assert_eq!(label(&c, id).as_deref(), Some("A"));
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;

    #[test]
    fn a_higher_layer_slider_knob_wins_over_a_point() {
        let mut c = geo_kernel::script::load("a = Slider(0, 10)\na = 5").unwrap();
        let slider = c.id("a").unwrap();
        let view = ViewTransform::new(geo_kernel::svg::View::fit(&c), 400.0, 300.0);
        let at = (138.0, 58.0);
        let (x, y) = view.screen_to_world(at.0, at.1);
        let point = c.add("P", geo_kernel::Def::FreePoint { x, y }).unwrap();
        let reach = Reach::square(3.0);
        assert_eq!(pick(&c, &view, at, &reach, None, |_| true), Some(point));
        c.set_drawing_style(
            slider,
            geo_kernel::kernel::DrawingStyle {
                layer: 1,
                ..Default::default()
            },
        );
        assert_eq!(
            pick(&c, &view, at, &reach, Some(point), |_| true),
            Some(slider)
        );
    }

    #[test]
    fn a_selected_track_wins_over_an_overlapping_knob() {
        let c = geo_kernel::script::load(
            "a = Slider(0, 10)\na = 5\nb = Slider(0, 10)\n\
             $sliderStyle(_62, true, 38, 58, 200, true, false, _, _)",
        )
        .unwrap();
        let (a, b) = (c.id("a").unwrap(), c.id("b").unwrap());
        let view = ViewTransform::new(geo_kernel::svg::View::fit(&c), 400.0, 300.0);
        let reach = Reach::square(3.0);
        assert_eq!(
            hit(&c, a, &view, (138.0, 58.0), 3.0, &reach),
            Some(HitType::SliderKnob)
        );
        assert_eq!(
            hit(&c, b, &view, (138.0, 58.0), 3.0, &reach),
            Some(HitType::Boundary)
        );
        assert_eq!(
            pick(&c, &view, (138.0, 58.0), &reach, Some(b), |_| true),
            Some(b)
        );
        let mut c = c;
        let (x, y) = view.screen_to_world(138.0, 58.0);
        let point = c.add("P", geo_kernel::Def::FreePoint { x, y }).unwrap();
        assert_eq!(
            pick(&c, &view, (138.0, 58.0), &reach, Some(b), |_| true),
            Some(point)
        );
    }
}

#[cfg(test)]
#[test]
fn canvas_list_hits_member_shapes() {
    let c = geo_kernel::script::load(
        "A = (0, 0)\nB = (3, 0)\ns = Segment(A, B)\nl = {(0, 2), s}\nn = {0, 2}",
    )
    .unwrap();
    let tr = ViewTransform::new(geo_kernel::svg::View::fit(&c), 400.0, 300.0);
    let reach = Reach::square(3.0);
    let test = |label, x, y| {
        hit(
            &c,
            c.id(label).unwrap(),
            &tr,
            tr.world_to_screen(x, y),
            3.0,
            &reach,
        )
    };
    assert_eq!(test("l", 0.0, 2.0), Some(HitType::Boundary));
    assert_eq!(test("l", 1.5, 0.0), Some(HitType::Boundary));
    assert_eq!(test("l", 1.5, 2.0), None);
    assert_eq!(test("n", 0.0, 0.0), None);
}

#[test]
fn picking_a_list_angle_follows_the_selected_interval() {
    use crate::{properties::Field, workbench::Workbench};
    let mut wb =
        Workbench::from_script("A = (3, 0)\nO = (0, 0)\nB = (1, 3)\nL = {Angle(A, O, B)}").unwrap();
    let probe = |wb: &Workbench, dx, dy| {
        let c = wb.construction();
        let tr = ViewTransform::new(geo_kernel::svg::View::fit(c), 400.0, 400.0);
        let origin = tr.world_to_screen(0.0, 0.0);
        hit(
            c,
            c.id("L").unwrap(),
            &tr,
            (origin.0 + dx, origin.1 - dy),
            3.0,
            &Reach::square(3.0),
        )
        .is_some()
    };
    assert!(probe(&wb, 8.0, 4.0));
    assert!(!probe(&wb, -8.0, -4.0));
    wb.edit_property(&["L".into()], Field::AngleInterval, "2", None)
        .unwrap();
    assert!(!probe(&wb, 8.0, 4.0));
    assert!(probe(&wb, -8.0, -4.0));
}

#[test]
fn list_angle_updates_its_sector_when_the_arms_move() {
    let mut c =
        geo_kernel::script::load("A = (3, 0)\nO = (0, 0)\nB = (1, 3)\nL = {Angle(A, O, B)}")
            .unwrap();
    let list = c.elements(c.id("L").unwrap()).unwrap();
    assert!(matches!(
        list.get(0),
        Some(geo_kernel::expr::Element::Value(Kind::Angle, _))
    ));
    let mut geometry = None;
    let mut budget = geo_kernel::expr::MAX_CANVAS_LIST_ITEMS;
    list.canvas_members(&c, &mut budget, |member| {
        geometry = member.angle(&c);
        std::ops::ControlFlow::Continue(())
    });
    assert!(
        geometry.is_some(),
        "member source: {:?}",
        list.object(0).map(|id| c.def(id))
    );
    let tr = ViewTransform::new(geo_kernel::svg::View::fit(&c), 400.0, 400.0);
    let origin = tr.world_to_screen(0.0, 0.0);
    let probe = |c: &Construction| {
        hit(
            c,
            c.id("L").unwrap(),
            &tr,
            (origin.0 + 8.0, origin.1 - 4.0),
            3.0,
            &Reach::square(3.0),
        )
    };
    assert!(probe(&c).is_some());
    c.move_point(c.id("B").unwrap(), 3.0, 0.0).unwrap();
    assert!(probe(&c).is_none());
}

#[cfg(test)]
#[test]
fn box_plot_hits_include_the_inside_whiskers_and_outlier_crosses() {
    // DrawBoxPlot.hit on Desktop with a three-pixel threshold, at 50 px/unit.
    let c = geo_kernel::script::load(
        "box = BoxPlot(1,1,{1,2,3,4,5})\nother = BoxPlot(1,1,{1,2,2,2,3,3,3,8},true)\nflat = BoxPlot(1,0,{1,2,3,4,5})",
    ).unwrap();
    let tr = ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -2.0,
            xmax: 10.0,
            ymin: -3.0,
            ymax: 5.0,
        },
        600.0,
        400.0,
    );
    let samples = [
        (3., 1.),
        (2., 1.4),
        (1.25, 1.),
        (1.25, 1.2),
        (1., 1.5),
        (1., 1.98),
        (1., 2.1),
        (1.25, 2.),
        (1.5, 2.),
        (4.25, 1.),
        (5., 1.2),
        (8., 1.),
        (8.08, 1.08),
    ];
    for (name, expected, cap) in [
        ("box", "YYY-YY--YYY--", "---YYYYY---"),
        ("other", "YYY-YY-----YY", "---YYYYY---"),
        ("flat", "Y-Y------Y---", "-----------"),
    ] {
        let id = c.id(name).unwrap();
        let check = |(x, y): (f64, f64), yes| {
            assert_eq!(
                hit(&c, id, &tr, (x.round(), y.round()), 3., &Reach::square(3.)),
                if yes { Some(HitType::Boundary) } else { None },
                "{name} at ({x}, {y})"
            );
        };
        for ((x, y), mark) in samples.into_iter().zip(expected.bytes()) {
            check(tr.world_to_screen(x, y), mark == b'Y');
        }
        let (x, y) = tr.world_to_screen(1.25, 1.);
        let (u, v) = tr.world_to_screen(1., 1.25);
        for (shift, mark) in (-5i32..=5).zip(cap.bytes()) {
            check((x, y + f64::from(shift)), shift.abs() < 3);
            check((u + f64::from(shift), v), mark == b'Y');
        }
    }
}

#[test]
fn desktop_box_plot_edges_follow_the_float_path_and_the_hit_budget() {
    // Desktop's GGeneralPathD has float coordinates. The headless path
    // stores doubles and gives different answers for noise and apart.
    let c = geo_kernel::script::load(
        "other = BoxPlot(1,1,{1,2,2,2,3,3,3,8},true)\n\
         thin = BoxPlot(1,1,{3,3,3,3,3})\n\
         huge = BoxPlot(1,1,{-1000000,-1000000,3,1000000,1000000})\n\
         noise = BoxPlot(1,1,{1.000000002,2,3,4,5})\n\
         visible = BoxPlot(1,1,{1.000002,2,3,4,5})\n\
         negative = BoxPlot(1,-1,{1,2,3,4,5})\n\
         apart = BoxPlot(1,1,{1,2,2,2,3,3,3,8.000000002},true)",
    )
    .unwrap();
    let tr = ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -4.3,
            xmax: 11.7,
            ymin: -5.7,
            ymax: 6.3,
        },
        800.,
        600.,
    );
    let samples = [
        (405, -50, 3),
        (406, -50, 3),
        (406, -44, 3),
        (407, -43, 3),
        (413, -50, 10),
        (414, -50, 10),
        (152, -80, 3),
        (153, -80, 3),
        (-90, -102, 3),
        (-90, -103, 3),
        (53, -62, 3),
        (53, -63, 3),
        (147, -25, 3),
        (150, -50, 3),
    ];
    for (name, expected) in [
        ("other", "Y-Y-Y-Y-----YY"),
        ("thin", "------YY-----Y"),
        ("huge", "YYYYYYYYY-YYYY"),
        ("noise", "------YY----YY"),
        ("visible", "------YY--YYYY"),
        ("negative", "------YY----YY"),
        ("apart", "Y-Y-Y-Y-----YY"),
    ] {
        let id = c.id(name).unwrap();
        for ((dx, dy, t), mark) in samples.into_iter().zip(expected.bytes()) {
            let at = (f64::from(215 + dx), f64::from(315 + dy));
            let hit = hit(&c, id, &tr, at, f64::from(t), &Reach::square(f64::from(t)));
            assert_eq!(
                hit.is_some(),
                mark == b'Y',
                "{name} at {at:?} with threshold {t}"
            );
        }
    }
    let chart = c.chart(c.id("other").unwrap()).unwrap();
    let count = chart.marks.len();
    for (left, refused) in [(0, true), (count - 1, true), (count, false)] {
        let mut work = ShapeWork {
            left,
            ..ShapeWork::new()
        };
        assert!(!box_plot_hit(chart, &tr, (590., 10.), 3., &mut work));
        assert_eq!((work.left, work.refused), (0, refused));
    }
}

#[test]
fn the_box_plot_menu_chooses_by_layer_then_point_or_numeric_hit() {
    // Desktop with GGeneralPathD, Hits.getTopHits and chooseGeo(true,false).
    // Reverse construction order and vary layers and eligibility as well.
    let chart = "box = BoxPlot(1,1,{1,2,3,4,5})";
    let view = ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -4.3,
            xmax: 11.7,
            ymin: -5.7,
            ymax: 6.3,
        },
        800.,
        600.,
    );
    for (other, pos, on_top) in [
        ("A = (3,1)", (3., 1.), "A"),
        ("B = (4,1)", (4., 1.), "B"),
        ("s = Segment((2,0.5),(4,0.5))", (2.5, 0.5), "box"),
        (
            "R = Polygon((3.5,1.2),(4.4,1.2),(4.4,1.8),(3.5,1.8))",
            (4., 1.5),
            "box",
        ),
        (
            "W = Polygon((4.55,0.4),(5.4,0.4),(5.4,1.6),(4.55,1.6))",
            (5., 1.),
            "box",
        ),
    ] {
        for script in [format!("{chart}\n{other}"), format!("{other}\n{chart}")] {
            let mut c = geo_kernel::script::load(&script).unwrap();
            let a = c.id("box").unwrap();
            let b = c.id(&other[..1]).unwrap();
            let at = view.world_to_screen(pos.0, pos.1);
            for (top, hidden, want) in [
                (None, false, c.id(on_top).unwrap()),
                (Some(a), false, a),
                (Some(b), false, b),
                (None, true, a),
            ] {
                for id in [a, b] {
                    let mut style = c.drawing_style(id);
                    style.layer = u8::from(top == Some(id));
                    c.set_drawing_style(id, style);
                }
                let choice = pick(&c, &view, at, &Reach::square(3.), None, |id| {
                    id == a || (!hidden && id == b)
                });
                assert_eq!(choice, Some(want), "{script}, top={top:?}, hidden={hidden}");
            }
        }
    }
}

#[test]
fn canvas_remaining_sector_chart_and_locus_hits_use_their_shapes() {
    let c = geo_kernel::script::load(
        "A = (0, 0)\nB = (2, 0)\nC = (0, 2)\na = CircularArc(A, B, C)\ns = CircularSector(A, B, C)\n\
         chart = PieChart({1, 2}, (4, 0), 2)\nk = Circle(A, B)\nP = Point(k)\nQ = Midpoint(P, A)\nl = Locus(Q, P)",
    )
    .unwrap();
    let view = ViewTransform::new(geo_kernel::svg::View::fit(&c), 800.0, 600.0);
    let reach = Reach::square(3.0);
    let at = |label, x, y| {
        hit(
            &c,
            c.id(label).unwrap(),
            &view,
            view.world_to_screen(x, y),
            3.0,
            &reach,
        )
    };
    assert_eq!(at("a", 0.5, 0.5), None);
    assert_eq!(at("s", 0.5, 0.5), Some(HitType::Filling));
    assert_eq!(at("chart", 4.5, 0.5), Some(HitType::Filling));
    assert_eq!(at("chart", 6.1, 0.0), None);
    assert_eq!(at("l", 0.0, 1.0), Some(HitType::Boundary));
    assert_eq!(at("l", 0.0, 0.0), None);
}

#[cfg(test)]
#[test]
fn canvas_remaining_image_picking_uses_the_raster_quad() {
    let file = include_bytes!("../../../golden/ggb/saved/saved-images-001.ggb");
    let imported = geo_import::import(file).unwrap();
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let view = ViewTransform::new(geo_kernel::svg::View::fit(&c), 800.0, 600.0);
    let reach = Reach::square(3.0);
    let mut checked = false;
    for (id, image) in c.images() {
        if image.style.background {
            continue;
        }
        let Some([a, _, b, _]) = c.image_quad_with_scales(id, view.xscale(), view.yscale()) else {
            continue;
        };
        let (x, y) = (0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]));
        let pos = if image.placement.is_screen() {
            (x, y)
        } else {
            view.world_to_screen(x, y)
        };
        assert_eq!(hit(&c, id, &view, pos, 3.0, &reach), Some(HitType::Filling));
        assert_eq!(hit(&c, id, &view, (-10000.0, -10000.0), 3.0, &reach), None);
        checked = true;
    }
    assert!(checked);
}

#[test]
fn canvas_picking_shares_the_list_allowance() {
    use std::fmt::Write as _;
    let mut script = String::new();
    for i in 0..16 {
        writeln!(script, "L{i} = Sequence((k, 10), k, 1, 4096)").unwrap();
    }
    script.push_str("L16 = {(0, 0)}\n");
    let c = geo_kernel::script::load(&script).unwrap();
    let tr = ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -5.0,
            xmax: 5.0,
            ymin: -5.0,
            ymax: 5.0,
        },
        400.0,
        400.0,
    );
    let at = tr.world_to_screen(0.0, 0.0);
    let reach = Reach::square(3.0);
    assert!(hits(&c, &tr, at, &reach, |_| true).is_empty());
    assert_eq!(pick(&c, &tr, at, &reach, None, |_| true), None);
    let last = c.id("L16").unwrap();
    assert_eq!(pick(&c, &tr, at, &reach, None, |id| id == last), Some(last));
}

#[test]
fn canvas_locus_picks_a_lone_sample_without_joining_gaps() {
    let points = [
        LocusPoint {
            x: 0.0,
            y: 0.0,
            line_to: false,
        },
        LocusPoint {
            x: 10.0,
            y: 0.0,
            line_to: false,
        },
    ];
    assert!(locus_meets_square(
        &points,
        |x, y| (x, y),
        (0.0, 0.0),
        1.0,
        0.0
    ));
    assert!(!locus_meets_square(
        &points,
        |x, y| (x, y),
        (5.0, 0.0),
        1.0,
        0.0
    ));
}

#[test]
fn canvas_sector_picking_respects_saved_fill() {
    let imported = geo_import::import(include_bytes!(
        "../../../golden/ggb/saved/saved-canvas-sector-001.xml"
    ))
    .unwrap();
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    let tr = ViewTransform::new(geo_kernel::svg::View::fit(&c), 800.0, 600.0);
    let at = |label, x, y| {
        hit(
            &c,
            c.id(label).unwrap(),
            &tr,
            tr.world_to_screen(x, y),
            3.0,
            &Reach::square(3.0),
        )
    };
    assert_eq!(at("s", 0.5, 0.5), None);
    assert_eq!(at("s", 1.0, 0.0), Some(HitType::Boundary));
    assert_eq!(at("shaded", 0.5, 0.5), Some(HitType::Filling));
}

#[test]
fn closing_dot_plot_first_member_uses_a_single_budget_unit() {
    let mut script = "L = Sequence(k, k, 1, 256)\nM = Sequence(k, k, 1, 257)\n".to_owned();
    for i in 0..17 {
        use std::fmt::Write as _;
        writeln!(script, "dots{i} = DotPlot(L)").unwrap();
    }
    script.push_str("longdots = DotPlot(M)");
    let c = geo_kernel::script::load(&script).unwrap();
    let tr = ViewTransform::new(geo_kernel::svg::View::fit(&c), 400.0, 300.0);
    let p = tr.world_to_screen(1.0, 1.0);
    let reach = Reach::square(3.0);
    let mut remaining = 18;
    for id in c.ids().filter(|&id| c.chart(id).is_some()) {
        assert!(hit_with_list_budget(&c, id, &tr, p, 3.0, &reach, &mut remaining).is_some());
    }
    assert_eq!(remaining, 0);
    let id = c.id("longdots").unwrap();
    assert!(hit_with_list_budget(&c, id, &tr, p, 3.0, &reach, &mut remaining).is_none());
}

/// What a press can hit does not depend on the lists before it.
#[test]
fn canvas_picking_reaches_the_lists_after_full_ones() {
    let view = geo_kernel::svg::View {
        xmin: -10.0,
        xmax: 10.0,
        ymin: -10.0,
        ymax: 10.0,
    };
    let tr = ViewTransform::new(view, 1000.0, 1000.0);
    let points = "l1 = Sequence((k / 800 - 3, sin(k)), k, 1, 5000)\n\
        l2 = Sequence((k / 800 - 3, cos(k)), k, 1, 5000)\n\
        l3 = {(3, 3), (4, 4)}\nl4 = {Circle((3, -3), 1)}";
    let functions: Vec<_> = (1..=5)
        .map(|k| format!("l{k} = Sequence(x^2 / 50 + {k} + n / 1000, n, 1, 100)"))
        .collect();
    let polygons = "l = Sequence(Polygon((k / 40 - 6, 0), (k / 40 - 5.9995, 0), 72), k, 1, 240)\n\
        m = Sequence(Polygon((k / 40 - 6, 5), (k / 40 - 5.9995, 5), 72), k, 1, 240)\n\
        n = {(3, -3)}";
    let cases = [
        (points, "l3", (3.0, 3.0)),
        (points, "l4", (4.0, -3.0)),
        (&functions.join("\n"), "l5", (0.0, 5.05)),
        (polygons, "n", (3.0, -3.0)),
    ];
    for (script, label, (x, y)) in cases {
        let c = geo_kernel::script::load(script).unwrap();
        let id = c.id(label).unwrap();
        let shown = |id| !c.label(id).starts_with('\0');
        for retry in [None, Some(12.0)] {
            let reach = Reach {
                retry,
                ..Reach::square(3.0)
            };
            // beside the object, so that a finger needs its larger square
            let (sx, sy) = tr.world_to_screen(x, y);
            let at = (sx + retry.map_or(0.0, |r| r - 1.0), sy);
            assert!(hits(&c, &tr, at, &reach, shown).contains(&id), "{label}");
            let picked = pick(&c, &tr, at, &reach, None, shown);
            assert_eq!(picked.map(|id| c.label(id)), Some(label));
        }
    }
}

/// A press tests both of two long loci in a list, also for a tool that puts
/// a point on the object.
#[test]
fn a_press_reaches_the_second_long_locus_of_a_list() {
    let c = geo_kernel::script::load(
        "a = SolveODE(x, -y, 3, 0, 100, 0.001)\nb = SolveODE(x, -y, 5, 0, 100, 0.001)\nL = {a, b}",
    )
    .unwrap();
    let view = geo_kernel::svg::View {
        xmin: -10.0,
        xmax: 10.0,
        ymin: -10.0,
        ymax: 10.0,
    };
    let tr = ViewTransform::new(view, 1000.0, 1000.0);
    let list = c.id("L").unwrap();
    let reach = Reach::square(3.0);
    let Value::Locus { len } = c.value(c.id("b").unwrap()) else {
        panic!("a locus")
    };
    assert_eq!(len, 100_000);
    let (x, y) = c
        .locus(c.id("b").unwrap())
        .map(|l| (l.points[500].x, l.points[500].y))
        .unwrap();
    let at = tr.world_to_screen(x, y);
    let found = hits_with_type(&c, &tr, at, &reach, |id| id == list);
    assert_eq!(found, (vec![(list, HitType::Boundary)], false));
}
