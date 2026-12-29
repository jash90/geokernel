// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HitDetector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawList.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The rectangle a tool drags out of the drawing, in the pixels of the
//! drawing area: the zoom in tool's (`processZoomRectangle`) and the
//! selection rectangle of the tools that take what it encloses as their
//! input (`allowSelectionRectangle`). A rectangle holds its two corners and
//! nothing else: a move of the drag only moves a corner, and what the
//! rectangle encloses is read once, at its release (`HitDetector.setHits`
//! over `Drawable.isInside`).

use crate::interact::ViewTransform;
use crate::style::{self, Palette};
use geo_kernel::algo::{arc::ArcData, vector};
use geo_kernel::expr::{Element, MAX_CANVAS_LIST_ITEMS};
use geo_kernel::kernel::{Construction, Id, Kind, Value};
use geo_kernel::ConicType;
use std::ops::ControlFlow;

/// The rectangle a tool drags out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rectangle {
    /// The zoom in tool's, which takes the ratio of the view when it is
    /// near it (`updateSelectionRectangle` with `keepScreenRatio`): `from`
    /// is the press and `to` the pointer.
    Zoom { from: (f64, f64), to: (f64, f64) },
    /// A selection rectangle.
    Selection(Selection),
}

/// A selection rectangle from the press to the pointer
/// (`updateSelectionRectangle`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Selection {
    from: (f64, f64),
    to: (f64, f64),
    started: bool,
}

/// `EuclidianController.SELECTION_RECT_THRESHOLD_SQR`: the pointer goes
/// further than its square root (about 14 px) from the press before the
/// rectangle exists.
pub const SELECTION_RECT_THRESHOLD_SQR: f64 = 200.0;

impl Rectangle {
    /// A selection rectangle whose press was at `from`.
    pub fn selection(from: (f64, f64)) -> Self {
        Self::Selection(Selection::start(from))
    }

    /// The zoom in tool's rectangle from a press at `from`.
    pub fn zoom(from: (f64, f64)) -> Self {
        Self::Zoom { from, to: from }
    }

    /// The pointer of the drag moved to `to`.
    pub fn drag_to(&mut self, to: (f64, f64)) {
        match self {
            Rectangle::Zoom { to: corner, .. } => *corner = to,
            Rectangle::Selection(selection) => selection.drag_to(to),
        }
    }
}

impl Selection {
    /// A rectangle whose press was at `from`; it does not exist yet.
    pub fn start(from: (f64, f64)) -> Self {
        Selection {
            from,
            to: from,
            started: false,
        }
    }

    /// The pointer of the drag moved to `to`.
    pub fn drag_to(&mut self, to: (f64, f64)) {
        self.to = to;
        let (dx, dy) = (to.0 - self.from.0, to.1 - self.from.1);
        self.started |= dx * dx + dy * dy > SELECTION_RECT_THRESHOLD_SQR;
    }

    /// Whether the rectangle exists: the pointer went beyond the threshold
    /// from the press once (`shouldUpdateSelectionRectangle`).
    pub fn started(&self) -> bool {
        self.started
    }

    /// The corner the pointer pulls.
    pub fn to(&self) -> (f64, f64) {
        self.to
    }

    /// The corners of the rectangle: (min x, min y, max x, max y).
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let (x0, x1) = if self.from.0 <= self.to.0 {
            (self.from.0, self.to.0)
        } else {
            (self.to.0, self.from.0)
        };
        let (y0, y1) = if self.from.1 <= self.to.1 {
            (self.from.1, self.to.1)
        } else {
            (self.to.1, self.from.1)
        };
        (x0, y0, x1, y1)
    }
}

/// Whether the screen point lies in the screen rectangle `bounds` (min x,
/// min y, max x, max y).
fn holds((x0, y0, x1, y1): (f64, f64, f64, f64), (sx, sy): (f64, f64)) -> bool {
    (x0..=x1).contains(&sx) && (y0..=y1).contains(&sy)
}

/// Whether the world point `(x, y)` lies in `bounds` with its whole drawn
/// disc (`DrawPoint.isInside`: `rect.contains(circle.getBounds())`), which
/// has the radius `radius`.
fn disc_holds(
    t: &ViewTransform,
    (x0, y0, x1, y1): (f64, f64, f64, f64),
    (x, y): (f64, f64),
    radius: f64,
) -> bool {
    if !(x.is_finite() && y.is_finite()) {
        return false;
    }
    let (sx, sy) = t.world_to_screen(x, y);
    sx - radius >= x0 && sx + radius <= x1 && sy - radius >= y0 && sy + radius <= y1
}

/// The radius the point `id` is drawn with on the canvas.
fn radius(c: &Construction, palette: &Palette, id: Id) -> f64 {
    style::point_radius(
        c,
        palette
            .imported_style(id)
            .and_then(|style| style.point_size),
        id,
    )
}

/// Whether the drawn shape of `id` lies inside the screen rectangle
/// `bounds` (`Drawable.isInside`). `work_left` pays for chained geometry and
/// vertices, and `None` says it ran out before the answer.
pub fn encloses(
    c: &Construction,
    palette: &Palette,
    id: Id,
    t: &ViewTransform,
    bounds: (f64, f64, f64, f64),
    work_left: &mut usize,
) -> Option<bool> {
    let screen = |x: f64, y: f64| t.world_to_screen(x, y);
    let world_inside = |(x, y)| holds(bounds, screen(x, y));
    let rect_inside = |[x, y, width, height]: [f64; 4]| {
        holds(bounds, (x, y)) && holds(bounds, (x + width, y + height))
    };
    let world_bounds_inside = |[xmin, xmax, ymin, ymax]: [f64; 4]| {
        world_inside((xmin, ymin)) && world_inside((xmax, ymax))
    };
    Some(match c.value(id) {
        Value::List { .. } => return list_encloses(c, palette, id, t, bounds, work_left),
        // `DrawTurtle.isInside`: the path and the bounds of the animal
        Value::Point { .. } if c.turtle(id).is_some() => {
            let turtle = c.turtle(id)?;
            *work_left = work_left.checked_sub(1 + turtle.drawn_steps() / 32)?;
            let mut inside = true;
            let pose = turtle.walk(screen, |from, to, _| {
                inside = inside && holds(bounds, from) && holds(bounds, to);
            });
            let half = geo_kernel::kernel::turtle::drawing::IMAGE_SIZE / 2.0;
            inside
                && pose.is_some_and(|pose| {
                    let (x, y) = pose.at;
                    holds(bounds, (x - half, y - half)) && holds(bounds, (x + half, y + half))
                })
        }
        Value::Point { x, y } => disc_holds(t, bounds, (x, y), radius(c, palette, id)),
        Value::Segment { x1, y1, x2, y2 } => [(x1, y1), (x2, y2)].into_iter().all(world_inside),
        Value::Vector { x, y } => {
            let start = match crate::start_point::vector(c, id) {
                Some(start) => start,
                None => vector::start_with_vertex_work(c, id, &mut Some(work_left))?,
            };
            start.is_some_and(|(sx, sy)| {
                vector_encloses(c, id, bounds, screen(sx, sy), screen(sx + x, sy + y))
            })
        }
        Value::Circle { cx, cy, r } => {
            world_inside((cx - r, cy - r)) && world_inside((cx + r, cy + r))
        }
        Value::Conic { ty } => c
            .conic(id)
            .is_some_and(|conic| conic_encloses(t, bounds, ty, &conic, radius(c, palette, id))),
        Value::Arc { .. } | Value::Sector { .. } => c
            .arc(id)
            .is_some_and(|part| encloses_part(&part, world_inside)),
        Value::Polygon { .. } | Value::PolyLine { .. } => {
            let mut vertices = c.vertices_with_work(id, work_left)?;
            vertices.size_hint().0 > 0 && vertices.all(|p| p.is_some_and(world_inside))
        }
        Value::Text => c
            .text_pixel_rect(id, screen)
            .is_some_and(|[x, y, right, bottom]| {
                holds(bounds, (f64::from(x), f64::from(y)))
                    && holds(bounds, (f64::from(right), f64::from(bottom)))
            }),
        Value::InputBox | Value::Button => rect_inside(
            crate::widget::Look::of(c, palette.imported_style(id), id).screen_rect(c, id, t),
        ),
        Value::Bool(_) => c.checkbox_position(id).is_some_and(|(x, y)| {
            let size = geo_kernel::kernel::control::CHECKBOX_HIT_SIZE;
            rect_inside([x, y, size, size])
        }),
        Value::Locus { .. } => c
            .locus(id)
            .and_then(|locus| locus.bounds())
            .is_some_and(world_bounds_inside),
        Value::PenStroke { .. } => {
            let stroke = c.stroke(id)?;
            *work_left = work_left.checked_sub(1 + stroke.points.len() / 32)?;
            stroke.bounds().is_some_and(world_bounds_inside)
        }
        Value::Image => {
            let image = c.image(id)?;
            !image.style.background
                && c.image_quad_with_scales(id, t.xscale(), t.yscale())
                    .is_some_and(|quad| {
                        quad.into_iter().all(|[x, y]| {
                            if image.placement.is_screen() {
                                holds(bounds, (x, y))
                            } else {
                                world_inside((x, y))
                            }
                        })
                    })
        }
        Value::PieChart => c
            .chart(id)
            .and_then(|chart| chart.bounds())
            .is_some_and(world_bounds_inside),
        Value::Curve { .. } => {
            // DrawParametricCurve.isInside uses the path's bounds. Use the
            // same samples as painting, before clipping clips an outside arm.
            *work_left = work_left.checked_sub(64)?;
            curve_encloses(world_inside, |visit| {
                geo_kernel::plot::cartesian_samples_complete(c, id, visit)
            })
        }
        Value::Function => plotted_curve_encloses(t, bounds, work_left, |frame| {
            geo_kernel::plot::function::object(c, id, frame, 0.0).paths
        })?,
        Value::ImplicitCurve => {
            *work_left = work_left.checked_sub(256)?;
            let view = t.view();
            let window = [
                view.xmin,
                view.xmax,
                view.ymin,
                view.ymax,
                t.xscale(),
                t.yscale(),
            ];
            c.implicit_locus(id, window).is_some_and(|points| {
                !points.is_empty() && points.iter().all(|p| world_inside((p.x, p.y)))
            })
        }
        Value::Number(_) if c.kind(id) == Kind::Angle => c
            .angle_geometry(id)
            .is_some_and(|angle| angle_encloses(c, id, t, bounds, angle)),
        Value::Number(_) if crate::hit::is_slider(c, id) => c
            .slider_geometry(id, (t.xscale(), t.yscale()), |(x, y)| screen(x, y))
            .is_some_and(|slider| {
                let (x, y) = slider.knob;
                let r = slider.radius;
                rect_inside([x - r, y - r, 2.0 * r, 2.0 * r])
            }),
        _ => false,
    })
}

fn angle_encloses(
    c: &Construction,
    style: Id,
    t: &ViewTransform,
    bounds: (f64, f64, f64, f64),
    angle: geo_kernel::kernel::angle::AngleGeometry,
) -> bool {
    use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};
    let (x, y) = t.world_to_screen(angle.center.0, angle.center.1);
    let radius = c.angle_radius(style, angle, (t.xscale() * t.yscale()).sqrt());
    let at = |direction: f64, distance| {
        let (sin, cos) = direction.sin_cos();
        (x + distance * cos, y - distance * sin)
    };
    if radius <= 0.0 || !holds(bounds, (x, y)) {
        return false;
    }
    if angle.is_right()
        && c.appearance(style).right_angle.unwrap_or(true)
        && crate::describe::right_angle_style() != 0
    {
        return [
            at(angle.start, radius * FRAC_1_SQRT_2),
            at(angle.start + FRAC_PI_2 / 2.0, radius),
            at(angle.start + FRAC_PI_2, radius * FRAC_1_SQRT_2),
        ]
        .into_iter()
        .all(|p| holds(bounds, p));
    }
    let extrema = (0..4)
        .map(|quarter| f64::from(quarter) * FRAC_PI_2)
        .filter(|direction| (*direction - angle.start).rem_euclid(TAU) <= angle.sweep);
    [angle.start, angle.start + angle.sweep]
        .into_iter()
        .chain(extrema)
        .all(|direction| holds(bounds, at(direction, radius)))
}

fn conic_encloses(
    t: &ViewTransform,
    bounds: (f64, f64, f64, f64),
    ty: ConicType,
    conic: &geo_kernel::ConicData,
    radius: f64,
) -> bool {
    let [x, y] = conic.midpoint;
    match ty {
        ConicType::SinglePoint => disc_holds(t, bounds, (x, y), radius),
        ConicType::Circle | ConicType::Ellipse => {
            let [a, b] = conic.half_axes;
            let [[ux, uy], [vx, vy]] = conic.eigenvec;
            let (dx, dy) = ((a * ux).hypot(b * vx), (a * uy).hypot(b * vy));
            holds(bounds, t.world_to_screen(x - dx, y - dy))
                && holds(bounds, t.world_to_screen(x + dx, y + dy))
        }
        _ => false,
    }
}

fn vector_encloses(
    c: &Construction,
    style: Id,
    bounds: (f64, f64, f64, f64),
    from: (f64, f64),
    tip: (f64, f64),
) -> bool {
    let thickness = f64::from(c.drawing_style(style).line_thickness);
    let open = c.appearance(style).vector_arrow.unwrap_or(false);
    let includes = |(x, y): (f64, f64), margin: f64| {
        holds(bounds, ((x - margin).floor(), (y - margin).floor()))
            && holds(bounds, ((x + margin).ceil(), (y + margin).ceil()))
    };
    let stroke = thickness / 4.0;
    if let Some(head) = crate::hit::vector_head(from, tip, thickness, open) {
        let body_end = if open {
            tip
        } else {
            ((head[0].0 + head[2].0) / 2.0, (head[0].1 + head[2].1) / 2.0)
        };
        let head_margin = if open { stroke } else { 0.0 };
        includes(from, stroke)
            && includes(body_end, stroke)
            && head.into_iter().all(|p| includes(p, head_margin))
    } else {
        includes(from, stroke) && includes(tip, stroke)
    }
}

/// The work of the members of a list that one unit of the rectangle pays for.
const MEMBERS_A_UNIT: usize = 16;

/// DrawList.isInside requires a nonempty drawable list and every drawable.
fn list_encloses(
    c: &Construction,
    palette: &Palette,
    id: Id,
    t: &ViewTransform,
    bounds: (f64, f64, f64, f64),
    work_left: &mut usize,
) -> Option<bool> {
    let Some(list) = c.elements(id) else {
        return Some(false);
    };
    if list.len() > MAX_CANVAS_LIST_ITEMS {
        return Some(false);
    }
    let outside = |(x, y)| !holds(bounds, t.world_to_screen(x, y));
    let mut items = MAX_CANVAS_LIST_ITEMS;
    // The members pay a sixteenth of what an object pays: a full list then
    // leaves something for the objects after it.
    let mut members_left = work_left.saturating_mul(MEMBERS_A_UNIT);
    let mut result = Some(false);
    let mut visited = false;
    let complete = list.canvas_members(c, &mut items, |member| {
        visited = true;
        if let Some(object) = member.object {
            result = encloses(c, palette, object, t, bounds, &mut members_left);
        } else {
            result = Some(match member.value {
                Value::Point { x, y } => {
                    disc_holds(t, bounds, (x, y), style::DEPENDENT_POINT_RADIUS)
                }
                Value::Vector { x, y } => vector_encloses(
                    c,
                    id,
                    bounds,
                    t.world_to_screen(0.0, 0.0),
                    t.world_to_screen(x, y),
                ),
                Value::Segment { x1, y1, x2, y2 } => !outside((x1, y1)) && !outside((x2, y2)),
                Value::Circle { cx, cy, r } => {
                    !outside((cx - r, cy - r)) && !outside((cx + r, cy + r))
                }
                Value::Conic { ty } => member.conic(c).is_some_and(|conic| {
                    conic_encloses(t, bounds, ty, &conic, style::DEPENDENT_POINT_RADIUS)
                }),
                Value::Curve { .. } => {
                    curve_encloses(|p| !outside(p), |visit| member.curve_samples(c, visit))
                }
                Value::Function => {
                    let plot = |frame: &_| member.curve_paths(c, frame);
                    let Some(inside) = plotted_curve_encloses(t, bounds, &mut members_left, plot)
                    else {
                        result = None;
                        return ControlFlow::Break(());
                    };
                    inside
                }
                Value::Text => {
                    let Some(text) = member.text().filter(|text| !text.is_empty()) else {
                        result = Some(false);
                        return ControlFlow::Break(());
                    };
                    let Some(left) = members_left.checked_sub(text.len().div_ceil(16)) else {
                        result = None;
                        return ControlFlow::Break(());
                    };
                    members_left = left;
                    let look = crate::widget::Look::of(c, palette.imported_style(id), id);
                    let style = geo_kernel::kernel::text::TextPresentation {
                        size: look.multiplier,
                        serif: look.serif,
                        bold: look.bold,
                        italic: look.italic,
                        ..Default::default()
                    };
                    let size = style.drawing_size(crate::describe::font_size());
                    let metrics =
                        geo_latex::plain_metrics(text, size, style.serif, style.bold, style.italic);
                    let (x, y) = t.world_to_screen(0.0, 0.0);
                    let [x, y] = style.aligned_top_left(
                        [x.trunc() as f32, y.trunc() as f32],
                        [metrics.width, metrics.height],
                        metrics.line_height,
                        metrics.baseline,
                    );
                    holds(bounds, (f64::from(x), f64::from(y)))
                        && holds(
                            bounds,
                            (f64::from(x + metrics.width), f64::from(y + metrics.height)),
                        )
                }
                Value::Number(_) => member
                    .angle(c)
                    .is_some_and(|angle| angle_encloses(c, id, t, bounds, angle)),
                Value::Arc { .. } | Value::Sector { .. } => member
                    .part()
                    .is_some_and(|part| encloses_part(&part, |p| !outside(p))),
                Value::Polygon { .. } | Value::PolyLine { .. } => {
                    let Some(vertices) = member.vertices() else {
                        result = Some(false);
                        return ControlFlow::Break(());
                    };
                    let Some(left) = members_left.checked_sub(vertices.len()) else {
                        result = None;
                        return ControlFlow::Break(());
                    };
                    members_left = left;
                    !vertices.is_empty() && vertices.iter().all(|p| p.is_some_and(|p| !outside(p)))
                }
                _ => false,
            });
        }
        if result == Some(true) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    });
    // A member is a few comparisons, or paid for above.
    let left = members_left.checked_sub((MAX_CANVAS_LIST_ITEMS - items).div_ceil(4));
    *work_left = left.unwrap_or(members_left) / MEMBERS_A_UNIT;
    left?;
    Some(result? && complete && visited)
}

fn curve_encloses(
    inside: impl Fn((f64, f64)) -> bool,
    samples: impl FnOnce(&mut dyn FnMut((f64, f64)) -> ControlFlow<()>) -> bool,
) -> bool {
    let mut seen = false;
    let complete = samples(&mut |p| {
        if p.0.is_finite() && p.1.is_finite() {
            seen = true;
            if !inside(p) {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    });
    complete && seen
}

fn plotted_curve_encloses(
    t: &ViewTransform,
    bounds: (f64, f64, f64, f64),
    work_left: &mut usize,
    plot: impl FnOnce(&geo_kernel::plot::Frame) -> Vec<geo_kernel::plot::Path>,
) -> Option<bool> {
    *work_left = work_left.checked_sub(256)?;
    let view = t.view();
    let frame = geo_kernel::plot::Frame::fit(
        view,
        (view.xmax - view.xmin) * t.xscale(),
        (view.ymax - view.ymin) * t.yscale(),
    );
    let paths = plot(&frame);
    Some(
        !paths.is_empty()
            && paths.into_iter().flatten().all(|(x, y)| {
                let (x, y) = frame.screen_to_world(x, y);
                holds(bounds, t.world_to_screen(x, y))
            }),
    )
}

fn encloses_part(part: &ArcData, inside: impl Fn((f64, f64)) -> bool) -> bool {
    use crate::hit::part_at;
    use std::f64::consts::{PI, TAU};
    if let Some(ends) = part.segment() {
        return part.defined && part.positive && ends.into_iter().all(inside);
    }
    if !part.defined || !part.is_curved() {
        return false;
    }
    let [a, b] = part.conic.half_axes;
    let [[ux, uy], [vx, vy]] = part.conic.eigenvec;
    let x = (b * vx).atan2(a * ux);
    let y = (b * vy).atan2(a * uy);
    let extrema = [x, x + PI, y, y + PI]
        .into_iter()
        .map(|angle| (angle - part.start).rem_euclid(TAU))
        .filter(|&offset| offset <= part.extent);
    let [cx, cy] = part.conic.midpoint;
    (!part.sector || inside((cx, cy)))
        && [0.0, part.extent]
            .into_iter()
            .chain(extrema)
            .all(|offset| inside(part_at(part, part.start + offset)))
}

/// Whether the list `id` of points lies inside `bounds` with every point it
/// draws (`DrawList.isInside`: every element drawable inside, and at least
/// one): an anonymous point as the canvas draws it, a named one with the
/// disc of its own. The canvas draws at most `MAX_CANVAS_LIST_ITEMS`
/// members of a list, so a longer one cannot be shown to lie inside; one
/// with anything but points in it does not.
pub fn point_list_encloses(
    c: &Construction,
    palette: &Palette,
    id: Id,
    t: &ViewTransform,
    bounds: (f64, f64, f64, f64),
) -> bool {
    let Some(list) = c.elements(id) else {
        return false;
    };
    if list.is_empty()
        || list.len() > MAX_CANVAS_LIST_ITEMS
        || list
            .iter()
            .any(|element| !matches!(element, Element::Value(Kind::Point, _)))
    {
        return false;
    }
    let mut inside = 0;
    let mut items = MAX_CANVAS_LIST_ITEMS;
    list.canvas_members(c, &mut items, |member| {
        let drawn = match member.object {
            Some(point) => radius(c, palette, point),
            None => style::DEPENDENT_POINT_RADIUS,
        };
        match member.value {
            Value::Point { x, y } if disc_holds(t, bounds, (x, y), drawn) => {
                inside += 1;
                ControlFlow::Continue(())
            }
            _ => ControlFlow::Break(()),
        }
    });
    inside == list.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mixed_list_requires_the_entire_vector_head() {
        let wb = crate::workbench::Workbench::from_script(
            "A = (0, 0)\nB = (3, 0)\nu = Vector(A, B)\nP = (1, 0)\nQ = (2, 0)\ns = Segment(P, Q)\nL = {u, s}",
        )
        .unwrap();
        let c = wb.construction();
        let id = c.id("L").unwrap();
        let t = ViewTransform::new(
            geo_kernel::svg::View {
                xmin: -4.0,
                xmax: 4.0,
                ymin: -4.0,
                ymax: 4.0,
            },
            400.0,
            400.0,
        );
        let palette = wb.palette();
        assert_eq!(
            encloses(c, &palette, id, &t, (190.0, 194.0, 355.0, 206.0), &mut 32),
            Some(true),
        );
        assert_eq!(
            encloses(c, &palette, id, &t, (190.0, 197.0, 355.0, 203.0), &mut 32),
            Some(false),
        );
        assert_eq!(
            crate::hit::hit(
                c,
                id,
                &t,
                (225.0, 200.0),
                3.0,
                &crate::hit::Reach::square(3.0),
            ),
            Some(crate::hit::HitType::Boundary),
        );
    }

    #[test]
    fn list_rectangles_enclose_anonymous_text_and_named_restricted_graphs() {
        let w = crate::workbench::Workbench::from_script(
            "L={\"Hello\", (0,0)}\nf(x)=x^2\ng=Function(f,-1,1)\nM={g}",
        )
        .unwrap();
        let c = w.construction();
        let t = ViewTransform::new(
            geo_kernel::svg::View {
                xmin: -4.0,
                xmax: 4.0,
                ymin: -4.0,
                ymax: 4.0,
            },
            400.0,
            400.0,
        );
        let palette = w.palette();
        let contains =
            |label, bounds| encloses(c, &palette, c.id(label).unwrap(), &t, bounds, &mut 1_024);
        assert_eq!(contains("L", (180.0, 170.0, 280.0, 230.0)), Some(true));
        assert_eq!(contains("L", (180.0, 170.0, 208.0, 230.0)), Some(false));
        assert_eq!(contains("M", (140.0, 140.0, 260.0, 210.0)), Some(true));
        assert_eq!(contains("M", (180.0, 140.0, 260.0, 210.0)), Some(false));
    }

    #[test]
    fn a_list_rectangle_checks_an_anonymous_restricted_graph() {
        let w = crate::workbench::Workbench::from_script("M={Function(x^2,-1,1)}").unwrap();
        let c = w.construction();
        let id = c.id("M").unwrap();
        let mut anonymous = false;
        assert!(c
            .elements(id)
            .unwrap()
            .canvas_members(c, &mut 256, |member| {
                anonymous |= member.object.is_none() && member.value == Value::Function;
                ControlFlow::Continue(())
            }));
        assert!(anonymous);
        let t = ViewTransform::new(
            geo_kernel::svg::View {
                xmin: -4.0,
                xmax: 4.0,
                ymin: -4.0,
                ymax: 4.0,
            },
            400.0,
            400.0,
        );
        let palette = w.palette();
        let contains = |bounds| encloses(c, &palette, id, &t, bounds, &mut 1_024);
        assert_eq!(contains((140.0, 140.0, 260.0, 210.0)), Some(true));
        assert_eq!(contains((180.0, 140.0, 260.0, 210.0)), Some(false));
    }

    /// Every list pays from the one allowance of the rectangle, and the
    /// objects after it still find theirs.
    #[test]
    fn a_rectangle_takes_what_comes_after_long_lists() {
        let t = ViewTransform::new(
            geo_kernel::svg::View {
                xmin: -10.0,
                xmax: 10.0,
                ymin: -10.0,
                ymax: 10.0,
            },
            1000.0,
            1000.0,
        );
        let last =
            "P = Polygon((-2, -2), (-1, -2), (-1, -1))\np = PolyLine((-4, -4), (-3, -4), (-3, -3))";
        let points: Vec<_> = (1..=4)
            .map(|k| format!("l{k} = Sequence((k / 800 - 3, sin(k + {k})), k, 1, 4096)"))
            .collect();
        let functions: Vec<_> = (0..20)
            .map(|k| format!("If(0 < x < 1, x + 0.{k:02})"))
            .collect();
        for (lists, count) in [
            (points.join("\n"), 4),
            (
                format!(
                    "L = {{{}}}\nSetVisibleInView(L, 1, true)",
                    functions.join(", ")
                ),
                1,
            ),
            (
                "L = Sequence(Polygon((k / 200, 0), (k / 200, 1), 4), k, 1, 1000)".to_owned(),
                1,
            ),
        ] {
            let w = crate::workbench::Workbench::from_script(&format!("{lists}\n{last}")).unwrap();
            let c = w.construction();
            let palette = w.palette();
            // `App::enclosed`
            let mut work = 4_096;
            let bounds = (1.0, 1.0, 999.0, 999.0);
            let found: Vec<_> = c
                .ids()
                .filter(|&id| w.is_drawn(id))
                .filter(|&id| encloses(c, &palette, id, &t, bounds, &mut work) == Some(true))
                .map(|id| c.label(id))
                .collect();
            for label in ["P", "p"] {
                assert!(found.contains(&label), "{lists:.40}: {found:?}");
            }
            let lists_found = found
                .iter()
                .filter(|l| l.to_lowercase().starts_with('l'))
                .count();
            assert_eq!(lists_found, count, "{lists:.40}: {found:?}");
        }
    }

    #[test]
    fn a_list_rectangle_checks_both_branches_of_a_fractional_power() {
        let w = crate::workbench::Workbench::from_script("f(x)=x^(2/3)\nM={f}").unwrap();
        let c = w.construction();
        let id = c.id("M").unwrap();
        let t = ViewTransform::new(
            geo_kernel::svg::View {
                xmin: -4.0,
                xmax: 4.0,
                ymin: -4.0,
                ymax: 4.0,
            },
            400.0,
            400.0,
        );
        let palette = w.palette();
        let contains = |bounds| encloses(c, &palette, id, &t, bounds, &mut 1_024);
        assert_eq!(contains((0.0, 70.0, 400.0, 210.0)), Some(true));
        assert_eq!(contains((195.0, 70.0, 400.0, 210.0)), Some(false));
    }

    #[test]
    fn a_list_rectangle_checks_the_bounds_of_its_named_curve() {
        let wb = crate::workbench::Workbench::from_script(
            "c = Curve(t, t(2 - t), t, 0, 2)\nL = {c, (1, 0)}\nM = Dilate(L, 2, (0, 0))",
        )
        .unwrap();
        let c = wb.construction();
        let list = c.id("L").unwrap();
        let image = c.id("M").unwrap();
        let t = ViewTransform::new(
            geo_kernel::svg::View {
                xmin: -4.0,
                xmax: 4.0,
                ymin: -4.0,
                ymax: 4.0,
            },
            400.0,
            400.0,
        );
        let palette = wb.palette();
        assert_eq!(
            encloses(
                c,
                &palette,
                list,
                &t,
                (195.0, 145.0, 305.0, 205.0),
                &mut 128
            ),
            Some(true),
        );
        assert_eq!(
            encloses(
                c,
                &palette,
                list,
                &t,
                (195.0, 158.0, 305.0, 205.0),
                &mut 128
            ),
            Some(false),
        );
        assert_eq!(
            encloses(
                c,
                &palette,
                image,
                &t,
                (195.0, 95.0, 405.0, 205.0),
                &mut 128
            ),
            Some(true),
        );
        assert_eq!(
            encloses(
                c,
                &palette,
                image,
                &t,
                (195.0, 113.0, 405.0, 205.0),
                &mut 128
            ),
            Some(false),
        );
        assert_eq!(
            crate::hit::hit(
                c,
                image,
                &t,
                (300.0, 100.0),
                3.0,
                &crate::hit::Reach::square(3.0),
            ),
            Some(crate::hit::HitType::Boundary),
        );
    }

    fn selection(from: (f64, f64), to: (f64, f64)) -> Selection {
        let mut s = Selection::start(from);
        s.drag_to(to);
        s
    }

    /// `shouldUpdateSelectionRectangle`: the rectangle exists once the
    /// pointer is more than the root of 200 px (about 14.1) from the press,
    /// and goes on existing when the pointer comes back.
    #[test]
    fn a_selection_starts_beyond_fourteen_pixels_and_stays() {
        let mut s = Selection::start((10.0, 20.0));
        s.drag_to((20.0, 30.0));
        assert!(!s.started(), "exactly 200 squared: not beyond");
        assert_eq!(s.bounds(), (10.0, 20.0, 20.0, 30.0));
        s.drag_to((20.0, 30.1));
        assert!(s.started());
        s.drag_to((10.0, 20.0));
        assert!(s.started(), "it is not taken back");
        assert_eq!(s.bounds(), (10.0, 20.0, 10.0, 20.0));
    }

    /// The rectangle is the plain one between the press and the pointer,
    /// whichever corner the drag goes to.
    #[test]
    fn a_selection_spans_the_press_and_the_pointer_in_any_direction() {
        assert_eq!(
            selection((30.0, 40.0), (10.0, 20.0)).bounds(),
            (10.0, 20.0, 30.0, 40.0)
        );
        assert_eq!(
            selection((10.0, 40.0), (30.0, 20.0)).bounds(),
            (10.0, 20.0, 30.0, 40.0)
        );
    }

    /// The zoom rectangle keeps its two corners as they are: its ratio is
    /// taken where it is drawn.
    #[test]
    fn the_zoom_rectangle_keeps_the_press_and_the_pointer() {
        let mut r = Rectangle::zoom((5.0, 6.0));
        assert_eq!(
            r,
            Rectangle::Zoom {
                from: (5.0, 6.0),
                to: (5.0, 6.0)
            }
        );
        r.drag_to((-3.0, 9.0));
        assert_eq!(
            r,
            Rectangle::Zoom {
                from: (5.0, 6.0),
                to: (-3.0, 9.0)
            }
        );
    }
}
