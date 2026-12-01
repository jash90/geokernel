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
use geo_kernel::expr::{Element, MAX_CANVAS_LIST_ITEMS};
use geo_kernel::kernel::{Construction, Id, Kind, Value};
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
/// `bounds` (`Drawable.isInside`): a point with its whole disc, a segment
/// by its end points, a circle by its bounding box, a polygon or a polyline
/// by its vertices. Anything else is never inside, a list among them (a
/// list of points is asked with [`point_list_encloses`]). `work_left` pays
/// for the vertices read; `None` says it ran out before the answer.
pub fn encloses(
    c: &Construction,
    palette: &Palette,
    id: Id,
    t: &ViewTransform,
    bounds: (f64, f64, f64, f64),
    work_left: &mut usize,
) -> Option<bool> {
    let screen = |x: f64, y: f64| t.world_to_screen(x, y);
    Some(match c.value(id) {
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
        Value::Segment { x1, y1, x2, y2 } => [(x1, y1), (x2, y2)]
            .iter()
            .all(|&p| holds(bounds, screen(p.0, p.1))),
        Value::Circle { cx, cy, r } => {
            holds(bounds, screen(cx - r, cy + r)) && holds(bounds, screen(cx + r, cy - r))
        }
        Value::Polygon { .. } | Value::PolyLine { .. } => {
            let mut vertices = c.vertices_with_work(id, work_left)?;
            vertices.size_hint().0 > 0
                && vertices.all(|p| p.is_some_and(|(x, y)| holds(bounds, screen(x, y))))
        }
        _ => false,
    })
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
    list.canvas_members(&mut items, |member| {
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
