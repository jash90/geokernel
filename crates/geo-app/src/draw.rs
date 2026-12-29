// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/plugin/EuclidianStyleConstants.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawList.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawText.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Draws the objects of a construction with `egui::Painter`.

use crate::arc;
use crate::geom::{ToCore, ToEgui};
use crate::highlight::{self, Highlight};
use crate::interact::ViewTransform;
use crate::labelpos;
use crate::shape;
use crate::style;
use crate::theme;
use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::{CircleShape, PathShape, TessellationOptions, Tessellator};
use eframe::egui::{vec2, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke};
use geo_app_core::fill::FillImage;
use geo_app_core::geom;
use geo_app_core::hatching::Pattern;
use geo_app_core::slope;
use geo_kernel::algo::vector;
use geo_kernel::kernel::appearance::default_label_mode;
use geo_kernel::kernel::{Construction, DrawingStyle, Id, Kind, Value};
use geo_kernel::{ConicType, LocusPoint};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

/// Point radii in pixels: point size 5 for free points, 4 for dependent ones.
pub use crate::style::FREE_POINT_RADIUS;
const DEPENDENT_POINT_RADIUS: f32 = 4.0;
/// Line thickness 5, drawn half as wide.
pub const CURVE_WIDTH: f32 = 2.5;

pub(crate) fn line_width(c: &Construction, id: Id, default: f32) -> f32 {
    let thickness = c.drawing_style(id).line_thickness as f32;
    default * (thickness / DrawingStyle::GRAPHICS_THICKNESS as f32) * LINE_SCALE.get()
}

thread_local! {
    /// How much thicker the lines of the view being painted are drawn.
    static LINE_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    /// Whether curves and loci are painted as their lines rather than as
    /// the triangles of their strokes, for a vector picture.
    static VECTOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether that picture is a PDF file, in which the reference gives
    /// hatches and pictures other opacities than in the view.
    pub(crate) static PDF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Higher-resolution geometry for a raster picture of the view.
    static RASTER_DETAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn raster_detail(enabled: bool) -> impl Drop {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            RASTER_DETAIL.set(self.0);
        }
    }
    Restore(RASTER_DETAIL.replace(enabled))
}

/// Paints curves and loci as lines until the guard is dropped: a vector
/// picture of the view (`vector_picture`), a PDF file or not, takes them as
/// paths.
pub(crate) fn vector_paths(pdf: bool) -> impl Drop {
    struct Restore(bool, bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            VECTOR.set(self.0);
            PDF.set(self.1);
        }
    }
    Restore(VECTOR.replace(true), PDF.replace(pdf))
}

/// Draws the lines `scale` times as thick until the guard is dropped.
pub(crate) fn scale_lines(scale: f32) -> impl Drop {
    struct Restore(f32);
    impl Drop for Restore {
        fn drop(&mut self) {
            LINE_SCALE.set(self.0);
        }
    }
    Restore(LINE_SCALE.replace(scale))
}
/// The chords each cubic piece of a pen stroke is drawn with.
const STROKE_STEPS: usize = 16;
/// The size of the labels and the base of the texts: the font size of the
/// document (`EuclidianView.fontPoint`).
fn label_font() -> f32 {
    crate::describe::font_size()
}

pub(crate) mod appearance;
mod arrows;
pub(crate) mod charts;
mod dash;
pub(crate) mod dropdown;
mod fill;
mod fill_image;
pub(crate) use fill_image::paint_button_picture;
pub(crate) mod hatch;
pub(crate) mod image;
mod inequality;
#[cfg(test)]
mod inequality_tests;
#[cfg(test)]
mod label_tests;
mod locus_label;
#[cfg(test)]
mod painting_tests;
mod region;
mod scan;
mod text;
mod trimmed;
mod turtle;
mod widget;
#[cfg(test)]
mod widget_tests;
#[cfg(test)]
mod window_painting_tests;

/// What the picture needs besides the construction.
pub struct Scene<'a> {
    pub visible: &'a dyn Fn(Id) -> bool,
    /// Hidden objects shown faintly (while the show/hide tool is active).
    pub ghost: &'a dyn Fn(Id) -> bool,
    pub selected: Option<Id>,
    /// The other selected objects, in the order of their ids.
    pub also_selected: &'a [Id],
    pub hovered: Option<Id>,
    /// The objects' colours (constant time each).
    pub palette: style::Palette<'a>,
    /// Skip the objects that draw nothing in the area (see `near_view`).
    /// Off only in the tests that check that skipping changes nothing.
    pub cull: bool,
    /// How many times the construction was rebuilt (`Workbench::rebuilds`):
    /// the drawings of conics and functions are kept while it stays.
    pub generation: u64,
    /// How far each label was moved from its place, in pixels.
    pub label_offset: &'a dyn Fn(Id) -> Option<(f64, f64)>,
    /// Where the painted labels went, in the area's coordinates, in the
    /// order they were painted: what a press of the move tool tests first
    /// (`EuclidianView.getLabelHit`). Cleared and filled by each paint.
    pub label_rects: Option<&'a RefCell<Vec<(Id, geom::Rect)>>>,
    /// The bodies of visible texts, in canvas coordinates for picking.
    pub text_rects: Option<&'a RefCell<Vec<(Id, geom::Rect)>>>,
    /// Visible InputBox and drop-down list widget positions in window
    /// coordinates.
    pub input_box_rects: Option<&'a RefCell<Vec<(Id, geom::Rect)>>>,
}

impl Scene<'_> {
    pub fn is_selected(&self, id: Id) -> bool {
        self.selected == Some(id) || self.also_selected.binary_search(&id).is_ok()
    }
}

/// How far outside the area, in pixels, an object's points may lie and
/// still be drawn: a point's disc and label (6 px off it), a segment's
/// label (12 px off it), a circle's label (12 px out) and every stroke all
/// stay within it, and so does the label rule below (an anchor at most
/// 20 px outside).
const NEAR: f64 = 32.0;

/// `ConstructionDefaults.DEFAULT_INEQUALITY_ALPHA`.
const INEQUALITY_OPACITY: f64 = 0.25;

/// An angle's sector, highlight and label stay within this distance
/// of its vertex, including the label margin.
const NEAR_ANGLE: f64 = 48.0;

/// Whether `id` may draw something in the `w` x `h` area: false only when
/// every shape and label of it certainly lies outside, so skipping it
/// changes no pixel. An ellipse is tested by its bounding box, a conic
/// that is one point by the point. Lines, rays, functions and the other
/// conics are unbounded and always drawn (their drawing is kept between
/// frames, see `curves`);
/// anything this does not know, or with a coordinate that is not finite
/// (the drawing code decides about those), too.
fn near_view(c: &Construction, id: Id, t: &ViewTransform, w: f64, h: f64) -> bool {
    let near = |pts: &mut dyn Iterator<Item = (f64, f64)>, margin: f64| {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut any = false;
        for (x, y) in pts {
            let (sx, sy) = t.world_to_screen(x, y);
            if !(sx.is_finite() && sy.is_finite()) {
                return true;
            }
            (x0, y0, x1, y1) = (x0.min(sx), y0.min(sy), x1.max(sx), y1.max(sy));
            any = true;
        }
        !any || (x1 >= -margin && x0 <= w + margin && y1 >= -margin && y0 <= h + margin)
    };
    match c.value(id) {
        // its lines are cut at the view when they are drawn
        Value::Point { .. } if c.turtle(id).is_some() => true,
        Value::Point { x, y } => near(&mut std::iter::once((x, y)), NEAR),
        Value::Segment { x1, y1, x2, y2 } => near(&mut [(x1, y1), (x2, y2)].into_iter(), NEAR),
        Value::Circle { cx, cy, r } => {
            near(&mut [(cx - r, cy - r), (cx + r, cy + r)].into_iter(), NEAR)
        }
        Value::Vector { x, y } => match vector_start(c, id) {
            Some((x0, y0)) => near(&mut [(x0, y0), (x0 + x, y0 + y)].into_iter(), NEAR),
            None => true,
        },
        Value::Polygon { .. } | Value::PolyLine { .. } => near(&mut c.vertices(id).flatten(), NEAR),
        Value::Locus { .. } => c
            .locus(id)
            .and_then(|l| l.bounds())
            .is_some_and(|[x0, x1, y0, y1]| near(&mut [(x0, y0), (x1, y1)].into_iter(), NEAR)),
        Value::PenStroke { .. } => c
            .stroke(id)
            .and_then(|s| s.bounds())
            .is_some_and(|[x0, x1, y0, y1]| near(&mut [(x0, y0), (x1, y1)].into_iter(), NEAR)),
        Value::Conic { .. } => match c.conic(id) {
            Some(d) if matches!(d.ty, ConicType::Ellipse | ConicType::Circle) => {
                let ([a, b], [e0, e1], [mx, my]) = (d.half_axes, d.eigenvec, d.midpoint);
                // Half the width and height of the box around the ellipse.
                let ex = (a * e0[0]).hypot(b * e1[0]);
                let ey = (a * e0[1]).hypot(b * e1[1]);
                near(
                    &mut [(mx - ex, my - ey), (mx + ex, my + ey)].into_iter(),
                    NEAR,
                )
            }
            Some(d) if d.ty == ConicType::SinglePoint => {
                near(&mut std::iter::once((d.midpoint[0], d.midpoint[1])), NEAR)
            }
            Some(d) if d.ty == ConicType::Empty || !d.defined => false,
            // The parameter ranges of an open conic are its cull test.
            Some(d) if matches!(d.ty, ConicType::Hyperbola | ConicType::Parabola) => {
                geo_kernel::plot::conic::reaches(&d, &geo_kernel::plot::Frame::fit(t.view(), w, h))
            }
            _ => true,
        },
        _ => true,
    }
}

/// Strokes the polyline `points` with the line type `style`
/// (`<lineStyle type=>`).
pub(crate) fn styled_path(painter: &Painter, points: Vec<Pos2>, stroke: Stroke, style: i32) {
    dash::path(painter, points, false, stroke, style);
}

/// A point: a filled disc with a thin dark ring.
pub fn point_shape(painter: &Painter, at: Pos2, fill: Color32, radius: f32) {
    if !RASTER_DETAIL.get() {
        let ring = theme::POINT_RING.gamma_multiply(f32::from(fill.a()) / 255.0);
        painter.circle(at, radius, fill, Stroke::new(1.0, ring));
        return;
    }
    crate::raster::coverage::ellipse(
        painter,
        at,
        vec2(radius, radius),
        fill,
        Stroke::new(1.0, Color32::from_black_alpha(fill.a())),
    );
}

/// A label's object, text (borrowed from the construction where it is the
/// bare label), anchor in the area, colour and alignment. The anchor is
/// kept in `f32`, as painted, which keeps the buffer of a frame's labels
/// the size it had before it carried the object.
type Label<'c> = (Id, Cow<'c, str>, (f32, f32), Color32, Align2);

fn label(
    id: Id,
    text: Cow<'_, str>,
    (x, y): (f64, f64),
    color: Color32,
    align: Align2,
) -> Label<'_> {
    (id, text, (x as f32, y as f32), color, align)
}

#[cfg(test)]
pub fn paint(painter: &Painter, rect: Rect, c: &Construction, t: &ViewTransform, scene: &Scene) {
    paint_with_list_budget(painter, rect, c, t, scene, &mut {
        geo_app_core::view::MAX_DESKTOP_FRAME_LIST_ITEMS
    });
}

pub fn paint_with_list_budget(
    painter: &Painter,
    rect: Rect,
    c: &Construction,
    t: &ViewTransform,
    scene: &Scene,
    list_items_left: &mut usize,
) {
    let previous_labels = scene.label_rects.map_or(0, |rects| {
        let mut rects = rects.borrow_mut();
        let count = rects.len();
        rects.clear();
        count
    });
    let label_capacity = if c.drawing_layers().nth(1).is_some() {
        0
    } else {
        previous_labels
    };
    if let Some(rects) = scene.text_rects {
        rects.borrow_mut().clear();
    }
    let charts = charts::Frame::new(painter, rect, c, t, scene.generation);
    hatch::cache(painter)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .begin_frame();
    fill_image::cache(painter.ctx())
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .begin_view(
            painter
                .ctx()
                .cumulative_frame_nr_for(eframe::egui::ViewportId::ROOT),
        );
    let mut curves = None;
    let mut regions = None;
    for layer in c.drawing_layers() {
        if c.images().len() != 0 {
            image::paint(painter, rect, c, t, Some(layer), scene.visible, scene.ghost);
        }
        paint_layer(
            painter,
            rect,
            c,
            t,
            scene,
            layer,
            (
                &mut curves,
                charts.as_ref(),
                list_items_left,
                &mut regions,
                label_capacity,
            ),
        );
    }
}

fn paint_layer<'c>(
    painter: &Painter,
    rect: Rect,
    c: &'c Construction,
    t: &ViewTransform,
    scene: &Scene,
    layer: u8,
    (curves, charts, list_items_left, regions, label_capacity): (
        &mut Option<crate::curves::Curves>,
        Option<&charts::Frame<'_>>,
        &mut usize,
        &mut Option<inequality::Kept>,
        usize,
    ),
) {
    let (w, h) = (rect.width() as f64, rect.height() as f64);
    let origin = rect.min;
    let p = |x: f64, y: f64| -> Pos2 {
        let (sx, sy) = t.world_to_screen(x, y);
        origin + vec2(sx as f32, sy as f32)
    };
    let screen = |x: f64, y: f64| t.world_to_screen(x, y);
    let in_rect = |s: (f64, f64)| s.0 >= 0.0 && s.0 <= w && s.1 >= 0.0 && s.1 <= h;
    let color = |id: Id| {
        let c = scene.palette.color(id).egui();
        if (scene.ghost)(id) {
            c.gamma_multiply(0.3)
        } else {
            c
        }
    };
    let saved_line = |id| {
        scene
            .palette
            .imported_style(id)
            .and_then(|style| style.line)
    };
    // `color` at the line opacity of `id` (`Drawable.getObjectColor`).
    let line_color = |id: Id, color: Color32| {
        c.appearance(id)
            .line_opacity
            .or_else(|| saved_line(id)?.opacity)
            .or_else(|| geo_app_core::style::line_opacity(c, id))
            .map_or(color, |alpha| {
                color.gamma_multiply(alpha.clamp(0, 255) as f32 / 255.0)
            })
    };
    let stroke_color = |id: Id| line_color(id, color(id));
    let fill_color = |id: Id| {
        let alpha = geo_app_core::fill::opacity(c, scene.palette.imported_style(id), id);
        fill::Look::plain(color(id), alpha).plain
    };
    // Whether anything asks for an interior fill of `id`: read before the
    // fill is resolved, which walks the members of a list.
    let may_fill = |id: Id| {
        let a = c.appearance(id);
        a.fill_opacity.is_some_and(|v| v > 0.0)
            || a.fill.as_ref().is_some_and(|f| f.pattern != 0)
            || a.saved_fill.as_ref().is_some_and(|saved| {
                saved.opacity.is_some_and(|alpha| alpha > 0.0)
                    || saved.style.as_ref().is_some_and(|fill| fill.pattern != 0)
            })
            || a.dynamic.channels[3].is_some()
            || scene.palette.imported_style(id).is_some_and(|s| {
                s.alpha.is_some_and(|v| v > 0.0)
                    || s.fill.as_ref().is_some_and(|f| f.pattern != 0)
                    || s.dynamic_color.as_ref().is_some_and(|d| d.alpha.is_some())
            })
            || matches!(
                c.kind(id),
                Kind::Polygon | Kind::Angle | Kind::Sector | Kind::Image
            )
            || (c.kind(id) == Kind::Number && c.is_function_area(id))
            || matches!(c.def(id), geo_kernel::Def::Chart(chart) if chart.is_box_plot())
    };
    // The interior fill in effect for an object, when it paints anything.
    let bounds = fill::Bounds::of(rect);
    let anchor = fill::Anchor::new(origin, painter.ctx().pixels_per_point());
    let tiles = hatch::cache(painter);
    // What the files of the objects saved, where a dialog edit may replace it.
    let saved_decoration = |id: Id| {
        scene
            .palette
            .imported_style(id)
            .and_then(|style| style.decoration)
    };
    let saved_ends = |id: Id| {
        scene.palette.imported_style(id).map_or([None; 2], |style| {
            style.ends.map(|end| end.map(|end| end as u8))
        })
    };
    let saved_inverse = |id: Id| {
        scene
            .palette
            .imported_style(id)
            .and_then(|style| style.fill.as_deref())
            .and_then(|fill| fill.inverse)
            .or_else(|| {
                c.appearance(id)
                    .saved_fill
                    .as_ref()?
                    .style
                    .as_ref()?
                    .inverse
            })
            .unwrap_or(false)
    };
    let interior = |id: Id| -> Option<(geo_app_core::fill::Fill, f64)> {
        may_fill(id).then_some(())?;
        let saved = scene.palette.imported_style(id);
        let fill = geo_app_core::fill::fill(c, saved, id)?;
        let opacity = geo_app_core::fill::opacity(c, saved, id);
        fill.paints(opacity).then_some((fill, opacity))
    };
    // The opacity that a hatch of `id` has in a PDF file.
    let pdf_opacity = |id: Id, opacity: f64| {
        if c.has_opaque_dynamic_color(id) {
            1.0
        } else {
            fill::eight_bit(opacity)
        }
    };
    let look = |id: Id, fill: &geo_app_core::fill::Fill, opacity: f64| {
        let color = color(id);
        if fill.pattern == Pattern::Image {
            let background = c
                .appearance(id)
                .text_background
                .or_else(|| scene.palette.imported_style(id)?.background)
                .map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a));
            return fill_image::look(
                painter,
                fill.image.as_ref(),
                color,
                background,
                opacity,
                (scene.ghost)(id),
            );
        }
        if !fill.pattern.is_hatch() {
            return fill::Look::plain(color, opacity);
        }
        // `HatchingHandler.createImage`: the object's background (white
        // by default) at the fill opacity, under the coloured marks.
        let background = c
            .appearance(id)
            .text_background
            .or_else(|| scene.palette.imported_style(id)?.background)
            .filter(|&rgba| rgba != [0; 4])
            .map_or(Color32::WHITE, |[r, g, b, _]| Color32::from_rgb(r, g, b));
        let paper = if (scene.ghost)(id) {
            background.gamma_multiply(0.3)
        } else {
            background
        };
        let stroke = line_width(c, id, CURVE_WIDTH);
        let mut tiles = tiles.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(pattern) = tiles.get(painter.ctx(), fill, stroke, hatch::User::Object) else {
            return fill::Look::plain(color, opacity);
        };
        let shown = fill::eight_bit(opacity);
        if PDF.get() {
            let opacity = pdf_opacity(id, opacity);
            return fill::Look::in_pdf((paper, shown), color, pattern, opacity);
        }
        fill::Look {
            plain: fill::faded(paper, shown),
            tint: color,
            pattern,
        }
    };
    let paint_region =
        |id: Id, region: fill::Region, fill: &geo_app_core::fill::Fill, opacity: f64| {
            let look = look(id, fill, opacity);
            // Only a kind the reference fills inversely (`isInverseFillable`).
            let triangles = if fill.inverse && geo_app_core::fill::is_inverse_fillable(c, id) {
                region.outside(bounds)
            } else {
                region.covering(bounds)
            };
            fill::paint(painter, &anchor, &triangles, &look);
        };
    let curve = |id: Id| Stroke::new(line_width(c, id, CURVE_WIDTH), stroke_color(id));
    let line_type = |id: Id| {
        c.appearance(id)
            .line_type
            .or_else(|| saved_line(id).map(|line| line.kind))
            .unwrap_or(0)
    };
    let line = |id: Id, points| appearance::line(painter, points, curve(id), line_type(id));
    let outline = |id: Id, points: Vec<Pos2>, closed: bool| {
        dash::path(painter, points, closed, curve(id), line_type(id));
    };
    let paint_vector = |id: Id, from: Pos2, tip: Pos2| {
        let open = c.appearance(id).vector_arrow.unwrap_or_else(|| {
            scene
                .palette
                .imported_style(id)
                .is_some_and(|style| style.head_style == Some(1))
        });
        let endpoints = |p: Pos2| (f64::from(p.x), f64::from(p.y));
        let thickness = f64::from(c.drawing_style(id).line_thickness);
        let Some(head) =
            geo_app_core::hit::vector_head(endpoints(from), endpoints(tip), thickness, open)
        else {
            line(id, [from, tip]);
            return;
        };
        let [left, tip, right] = head.map(|(x, y)| Pos2::new(x as f32, y as f32));
        if open {
            line(id, [from, tip]);
            painter.add(Shape::line(vec![left, tip, right], curve(id)));
        } else {
            line(id, [from, left.lerp(right, 0.5)]);
            painter.add(Shape::convex_polygon(
                vec![tip, left, right],
                stroke_color(id),
                Stroke::NONE,
            ));
        }
    };

    // Used to draw an "infinite" line as a segment longer than the view.
    let v = t.view();
    let (vw, vh) = (v.xmax - v.xmin, v.ymax - v.ymin);
    let (mx, my) = (0.5 * (v.xmin + v.xmax), 0.5 * (v.ymin + v.ymax));
    let reach = (w / t.xscale()).hypot(h / t.yscale()).max(vw.hypot(vh));

    let layered = layer != 0 || c.drawing_layers().nth(1).is_some();
    let has_charts = charts.is_some();
    // A caller can reveal hidden objects but cannot recreate the drawing
    // removed by GeoNumeric when it took the numeric default style.
    let visible = |id| !c.number_off_drawing(id) && (scene.visible)(id);
    let mut angles = Vec::new();
    let ids: Vec<Id> = c
        .ids()
        .filter(|&id| {
            if !visible(id)
                || (layered && c.drawing_style(id).layer != layer)
                || (has_charts
                    && c.kind(id) != Kind::Function
                    && matches!(c.def(id), geo_kernel::Def::Chart(_)))
            {
                return false;
            }
            // A moved label may lie anywhere: its object is never skipped.
            if let Some(angle) = c.angle_geometry(id) {
                let (x, y) = screen(angle.center.0, angle.center.1);
                let margin = c
                    .appearance(id)
                    .angle_radius
                    .map_or(NEAR_ANGLE, |r| f64::from(r.clamp(10, 100)) + 20.0);
                if !scene.cull
                    || ((-margin..=w + margin).contains(&x) && (-margin..=h + margin).contains(&y))
                    || (scene.label_offset)(id).is_some()
                {
                    angles.push((id, angle));
                }
                return false;
            }
            !scene.cull
                || near_view(c, id, t, w, h)
                || (scene.label_offset)(id).is_some()
                || (may_fill(id)
                    && c.appearance(id)
                        .fill
                        .as_ref()
                        .and_then(|fill| fill.inverse)
                        .unwrap_or_else(|| saved_inverse(id)))
        })
        .collect();
    let mut labels: Vec<Label<'c>> =
        Vec::with_capacity(label_capacity.min(ids.len() + angles.len()));
    // Curved outlines are tessellated and kept between frames.
    let is_curve = |id: Id| match c.value(id) {
        Value::Curve { .. } => true,
        Value::Function => {
            !matches!(c.def(id), geo_kernel::Def::Chart(_)) && !c.is_boolean_function(id)
        }
        Value::Conic { .. } | Value::Arc { .. } | Value::Sector { .. } | Value::ImplicitCurve => {
            true
        }
        Value::Undefined => matches!(c.kind(id), Kind::Arc | Kind::Sector),
        _ => false,
    };
    if curves.is_none()
        && (ids.iter().any(|&id| is_curve(id))
            || [scene.hovered, scene.selected]
                .into_iter()
                .flatten()
                .chain(scene.also_selected.iter().copied())
                .filter(|&id| c.exists(id))
                .any(is_curve))
    {
        *curves = Some(crate::curves::Curves::new(
            painter,
            rect,
            t,
            scene.generation,
        ));
    }

    // Highlights go under the objects, in the object's own colour.
    let marked = [(scene.hovered, false), (scene.selected, true)];
    let marked = marked
        .into_iter()
        .filter_map(|(id, strong)| Some((id?, strong)))
        .chain(scene.also_selected.iter().map(|&id| (id, true)));
    for (id, strong) in marked {
        if !c.exists(id) || !visible(id) || c.drawing_style(id).layer != layer {
            continue;
        }
        if matches!(c.value(id), Value::Polygon { .. }) {
            if let Some(pts) = crate::hit::screen_vertices(c, id, t) {
                let alpha = if strong { 0.35 } else { 0.2 };
                let points = pts
                    .iter()
                    .map(|&(x, y)| origin + vec2(x as f32, y as f32))
                    .collect();
                let glow = Stroke::new(8.0, scene.palette.color(id).egui().gamma_multiply(alpha));
                painter.add(Shape::closed_line(points, glow));
            }
            continue;
        }
        if let Some(drawn) = curves.as_ref().and_then(|k| k.get(c, id, stroke_color(id))) {
            let alpha = if strong { 0.35 } else { 0.2 };
            let glow = Stroke::new(8.0, scene.palette.color(id).egui().gamma_multiply(alpha));
            for path in drawn.paths() {
                painter.add(Shape::line(path, glow));
            }
            continue;
        }
        if let Some(turtle) = c.turtle(id) {
            let alpha = if strong { 0.35 } else { 0.2 };
            let glow = Stroke::new(8.0, scene.palette.color(id).egui().gamma_multiply(alpha));
            turtle::paint_path(painter, rect, turtle, |x, y| t.world_to_screen(x, y), glow);
            continue;
        }
        if let Value::Circle { cx, cy, r } = c.value(id) {
            let alpha = if strong { 0.35 } else { 0.2 };
            let glow = Stroke::new(8.0, scene.palette.color(id).egui().gamma_multiply(alpha));
            let style = (glow, 0);
            paint_circle(
                painter,
                rect,
                t,
                (cx, cy, r),
                style,
                Color32::TRANSPARENT,
                &mut |_| {},
            );
            continue;
        }
        if let Value::PolyLine { .. } = c.value(id) {
            let alpha = if strong { 0.35 } else { 0.2 };
            let glow = Stroke::new(8.0, scene.palette.color(id).egui().gamma_multiply(alpha));
            // an undefined vertex leaves a gap
            let vertices: Vec<_> = c.vertices(id).collect();
            for run in vertices.split(Option::is_none).filter(|run| run.len() > 1) {
                let points = run.iter().flatten().map(|&(x, y)| p(x, y)).collect();
                painter.add(Shape::line(points, glow));
            }
            continue;
        }
        if let Value::Image = c.value(id) {
            image::paint_frame(painter, rect, c, t, id);
            continue;
        }
        // A list highlights the members it draws itself (`DrawList.draw`:
        // `setHighlighted`).
        if let Some(list) = c.elements(id).filter(|_| !dropdown::is_drop_down(c, id)) {
            let look = (scene.palette.color(id).egui(), strong);
            let mut left = *list_items_left;
            list.canvas_members(c, &mut left, |member| {
                if member.object.is_none() {
                    paint_member_highlight(painter, rect, c, t, &member, look);
                }
                std::ops::ControlFlow::Continue(())
            });
            continue;
        }
        let value = match c.value(id) {
            Value::Vector { x, y } => match vector_start(c, id) {
                Some((x0, y0)) => Value::Segment {
                    x1: x0,
                    y1: y0,
                    x2: x0 + x,
                    y2: y0 + y,
                },
                None => continue,
            },
            value => value,
        };
        if let Some(hl) = highlight::of_value(&value, t, w, h) {
            let col = scene.palette.color(id).egui();
            paint_highlight(painter, rect, hl, col, strong);
        }
    }

    let paint_chart = |id,
                       chart: &geo_kernel::algo::charts::ChartData,
                       labels: &mut Vec<Label<'c>>| {
        let Some(frame) = charts else {
            return;
        };
        let col = color(id);
        let saved = scene.palette.imported_style(id);
        let opacity = geo_app_core::fill::opacity(c, saved, id);
        let slices = (|| {
            let object = geo_app_core::fill::fill(c, saved, id).filter(|fill| {
                fill.pattern.is_hatch() || (fill.pattern == Pattern::Image && fill.image.is_some())
            });
            let parts = geo_app_core::chart_parts::Parts::of(c, saved, id);
            if object.is_none() && parts.is_empty() {
                return Vec::new();
            }
            let background = c
                .appearance(id)
                .text_background
                .or_else(|| saved?.background);
            let parent = charts::Parent {
                color: col,
                opacity,
                fill: object.map(|fill| {
                    let look = look(id, &fill, opacity);
                    (fill.pattern, look)
                }),
                background,
                pdf: PDF.get().then(|| match &chart.pie {
                    Some(_) => f64::from(line_color(id, Color32::WHITE).a()) / 255.0,
                    // a histogram is filled as any other object
                    None if chart.parts() == 0 => pdf_opacity(id, opacity),
                    None => 1.0,
                }),
            };
            let stroke = line_width(c, id, CURVE_WIDTH);
            let mut tiles = tiles.lock().unwrap_or_else(|e| e.into_inner());
            charts::looks(
                chart,
                &parts,
                &parent,
                |color| line_color(id, color),
                |hatch| tiles.get(painter.ctx(), hatch, stroke, hatch::User::Part),
                |image, alpha| {
                    let paper =
                        background.map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a));
                    let image = geo_app_core::fill::FillImage::Raster(image.clone());
                    fill_image::look(painter, Some(&image), col, paper, alpha, (scene.ghost)(id))
                },
            )
        })();
        // The bars, sticks and steps without a colour of their own keep the
        // opaque colour of the object (`DrawBarGraph.draw`).
        let outlined = chart.pie.is_some() || c.kind(id) == Kind::Number && !c.has_chart_parts(id);
        let style = charts::Style {
            opacity,
            line_type: line_type(id),
            point: style::point_radius(c, saved.and_then(|saved| saved.point_size), id) as f32,
            stroke: if outlined { stroke_color(id) } else { col },
            slices,
        };
        if matches!(c.def(id), geo_kernel::Def::Chart(def) if def.is_box_plot()) {
            if let Some((fill, opacity)) = interior(id) {
                for mark in &chart.marks {
                    if let geo_kernel::algo::charts::ChartMark::Box {
                        x: [left, right],
                        y: [bottom, top],
                    } = *mark
                    {
                        let points = [
                            screen(left, bottom),
                            screen(left, top),
                            screen(right, top),
                            screen(right, bottom),
                        ];
                        if let Some(region) = fill::Region::closed(points.to_vec()) {
                            paint_region(id, region, &fill, opacity);
                        }
                    }
                }
            }
        }
        if let Some(at) = frame.draw(c, id, chart, col, style) {
            labels.push(label(
                id,
                Cow::Borrowed(c.label(id)),
                at,
                col,
                Align2::LEFT_BOTTOM,
            ));
        }
    };
    let paint_charts = |low, high, labels: &mut Vec<Label<'c>>| {
        for (id, chart) in c.charts() {
            let (chart_layer, priority, _) = c.drawing_order(id);
            if chart_layer == layer
                && (low..=high).contains(&priority)
                && visible(id)
                && c.value(id).is_defined()
            {
                paint_chart(id, chart, labels);
            }
        }
    };
    paint_charts(0, 49, &mut labels);

    // Angles first: their sectors lie under the lines.
    let paint_angle = |id,
                       angle: geo_kernel::kernel::angle::AngleGeometry,
                       labels: Option<&mut Vec<Label<'c>>>| {
        // With the scales apart the sector keeps one radius, the
        // geometric mean of the scales (exact whenever they are equal).
        let radius = c.angle_radius(id, angle, (t.xscale() * t.yscale()).sqrt()) as f32;
        if radius <= 0.0 {
            return;
        }
        let vertex = p(angle.center.0, angle.center.1);
        let col = color(id);
        let fill = fill_color(id);
        let stroke = Stroke::new(line_width(c, id, 1.5), stroke_color(id));
        let line_type = line_type(id);
        let at = |direction: f64, distance: f32| {
            let (sin, cos) = direction.sin_cos();
            vertex + vec2(cos as f32, -(sin as f32)) * distance
        };
        let half = angle.start + angle.sweep / 2.0;
        let highlight = if scene.is_selected(id) {
            0.35
        } else if scene.hovered == Some(id) {
            0.2
        } else {
            0.0
        };
        let end = angle.start + angle.sweep;
        // A pattern covers the sector in the object's colour over white.
        let pattern = interior(id).filter(|(fill, _)| fill.pattern != Pattern::Standard);
        let paint_sector = |points: &[Pos2]| {
            if let Some((fill, opacity)) = &pattern {
                let outline: Vec<fill::Point> = points
                    .iter()
                    .map(|&q| (f64::from(q.x - origin.x), f64::from(q.y - origin.y)))
                    .collect();
                if let Some(region) = fill::Region::fan(
                    outline,
                    (
                        f64::from(points[0].x - origin.x),
                        f64::from(points[0].y - origin.y),
                    ),
                ) {
                    paint_region(id, region, fill, *opacity);
                }
            }
        };
        let mark = match angle.is_right() && c.appearance(id).right_angle.unwrap_or(true) {
            true => crate::describe::right_angle_style(),
            false => 0,
        };
        if mark == 3 {
            // the offset corner of `RIGHT_ANGLE_STYLE_L`, never filled
            let side = radius * std::f32::consts::FRAC_1_SQRT_2;
            let corner = at(half, side * 0.4 * std::f32::consts::SQRT_2);
            let points = vec![
                corner + (at(angle.start, side) - vertex),
                corner,
                corner + (at(end, side) - vertex),
            ];
            if highlight > 0.0 {
                painter.add(Shape::line(
                    points.clone(),
                    Stroke::new(8.0, col.gamma_multiply(highlight)),
                ));
            }
            dash::path(painter, points, false, stroke, line_type);
        } else if mark == 1 {
            let side = radius * std::f32::consts::FRAC_1_SQRT_2;
            let points = vec![
                vertex,
                at(angle.start, side),
                at(half, radius),
                at(end, side),
            ];
            if highlight > 0.0 {
                painter.add(Shape::closed_line(
                    points.clone(),
                    Stroke::new(8.0, col.gamma_multiply(highlight)),
                ));
            }
            match &pattern {
                Some(_) => {
                    paint_sector(&points);
                    dash::path(painter, points, true, stroke, line_type);
                }
                None if dash::is_dashed(line_type) => {
                    painter.add(Shape::convex_polygon(points.clone(), fill, Stroke::NONE));
                    dash::path(painter, points, true, stroke, line_type);
                }
                None => {
                    painter.add(Shape::convex_polygon(points, fill, stroke));
                }
            }
        } else {
            // About 0.25 px maximum deviation at the default radius.
            let n = (angle.sweep / 0.25).ceil().max(1.0) as usize;
            let mut points = Vec::with_capacity(n + 2);
            points.push(vertex);
            points.extend(
                (0..=n).map(|i| at(angle.start + angle.sweep * i as f64 / n as f64, radius)),
            );
            if pattern.is_some() {
                paint_sector(&points);
            } else {
                let mut mesh = Mesh::default();
                mesh.vertices.reserve(points.len());
                mesh.indices.reserve(3 * n);
                for &point in &points {
                    mesh.colored_vertex(point, fill);
                }
                for i in 1..=n as u32 {
                    mesh.add_triangle(0, i, i + 1);
                }
                painter.add(Shape::mesh(mesh));
            }
            if highlight > 0.0 {
                painter.add(Shape::closed_line(
                    points.clone(),
                    Stroke::new(8.0, col.gamma_multiply(highlight)),
                ));
            }
            dash::path(painter, points, true, stroke, line_type);
            if mark == 2 {
                painter.circle_filled(at(half, radius / 1.7), stroke.width.max(1.0) + 0.5, col);
            }
            // The decoration of an angle not shown as a right angle
            // (`DrawAngle.update`): an edit, else what the file saved.
            let marks = c
                .appearance(id)
                .decoration
                .or_else(|| {
                    scene
                        .palette
                        .imported_style(id)
                        .and_then(|style| u8::try_from(style.decoration?).ok())
                })
                .unwrap_or(0)
                .min(7);
            if marks != 0 && mark == 0 {
                appearance::angle_marks(
                    painter,
                    &at,
                    angle.start,
                    angle.sweep,
                    f64::from(radius),
                    c.drawing_style(id).line_thickness,
                    (stroke, line_type),
                    stroke_color(id),
                    (t.xscale(), t.yscale()),
                    marks,
                );
            }
        }
        if let Some(labels) = labels {
            let mid = at(half, radius / 1.7) - origin;
            labels.push(label(
                id,
                Cow::Owned(format!(
                    "{} = {}",
                    c.label(id),
                    crate::describe::degrees(angle.sweep)
                )),
                (f64::from(mid.x) - 3.0, f64::from(mid.y) + 5.0),
                col,
                Align2::LEFT_BOTTOM,
            ));
        }
    };
    for (id, angle) in angles {
        paint_angle(id, angle, Some(&mut labels));
    }

    // Polygons: a translucent fill and an outline, under the lines. Their
    // sides are segments of their own, drawn with the other segments.
    for &id in &ids {
        let closed = match c.value(id) {
            Value::Polygon { .. } => true,
            Value::PolyLine { .. } => false,
            _ => continue,
        };
        if closed {
            let Some(pts) = crate::hit::screen_vertices(c, id, t) else {
                continue;
            };
            if c.drawing_style(id).show_label {
                // `DrawPolygon.update`: the mean of the vertices
                let (x, y) = pts.iter().fold((0.0, 0.0), |(x, y), p| (x + p.0, y + p.1));
                let n = pts.len() as f64;
                labels.push(label(
                    id,
                    Cow::Borrowed(c.label(id)),
                    ((x / n).trunc(), (y / n).trunc()),
                    color(id),
                    Align2::LEFT_BOTTOM,
                ));
            }
            let points: Vec<Pos2> = pts
                .iter()
                .map(|&(x, y)| origin + vec2(x as f32, y as f32))
                .collect();
            // A pattern, or an inverse fill, covers other triangles.
            match interior(id).filter(|(fill, _)| fill.pattern != Pattern::Standard || fill.inverse)
            {
                Some((fill, opacity)) => {
                    if let Some(region) = fill::Region::closed(pts) {
                        paint_region(id, region, &fill, opacity);
                    }
                }
                None => {
                    let mut mesh = Mesh::default();
                    let fill = fill_color(id);
                    for &p in &points {
                        mesh.colored_vertex(p, fill);
                    }
                    for [a, b, d] in shape::triangulate(&pts) {
                        mesh.add_triangle(a as u32, b as u32, d as u32);
                    }
                    painter.add(Shape::mesh(mesh));
                }
            }
            outline(id, points, true);
        } else {
            // An undefined vertex leaves a gap.
            let mut run: Vec<Pos2> = Vec::new();
            for v in c.vertices(id).chain([None]) {
                match v {
                    Some((x, y)) => run.push(p(x, y)),
                    None if run.len() >= 2 => {
                        outline(id, std::mem::take(&mut run), false);
                    }
                    None => run.clear(),
                }
            }
        }
    }

    paint_charts(50, 69, &mut labels);

    for &id in &ids {
        if let Value::Circle { cx, cy, r } = c.value(id) {
            if !r.is_finite() {
                continue;
            }
            // The inside of a filled circle lies under its outline.
            let mut plain = Color32::TRANSPARENT;
            if let Some((fill, opacity)) = interior(id) {
                if RASTER_DETAIL.get()
                    && fill.pattern == Pattern::Standard
                    && !fill.inverse
                    && r > 0.0
                    && r * t.xscale().max(t.yscale()) <= arc::ARC_RADIUS
                {
                    plain = fill::Look::plain(color(id), opacity).plain;
                } else if let Some(region) = fill::Region::circle((cx, cy, r), t, bounds) {
                    paint_region(id, region, &fill, opacity);
                }
            }
            let stroke = (curve(id), line_type(id));
            paint_circle(painter, rect, t, (cx, cy, r), stroke, plain, &mut |pos| {
                labels.push(label(
                    id,
                    Cow::Borrowed(c.label(id)),
                    pos,
                    color(id),
                    Align2::CENTER_CENTER,
                ));
            });
        }
    }
    for functions in [false, true] {
        if functions {
            paint_charts(70, 89, &mut labels);
        }
        for &id in &ids {
            if (c.kind(id) == Kind::Function) != functions {
                continue;
            }
            if functions && has_charts {
                if let Some(chart) = c.chart(id) {
                    if c.value(id).is_defined() {
                        paint_chart(id, chart, &mut labels);
                    }
                    continue;
                }
            }
            if !is_curve(id) {
                continue;
            }
            let Some(drawn) = curves
                .as_ref()
                .and_then(|curves| curves.get(c, id, stroke_color(id)))
            else {
                continue;
            };
            // The inside of a filled conic, part or curve lies under its
            // stroke.
            if let Some((fill, opacity)) = interior(id) {
                for region in curve_regions(c, id, drawn.paths(), origin, t, bounds) {
                    paint_region(id, region, &fill, opacity);
                }
            }
            if dash::is_dashed(line_type(id)) || VECTOR.get() {
                for path in drawn.paths() {
                    outline(id, path, false);
                }
            } else if !drawn.mesh.is_empty() {
                let idx = painter.add(Shape::Mesh(drawn.mesh.clone()));
                if drawn.mesh_transform != TSTransform::IDENTITY {
                    painter.ctx().graphics_mut(|layers| {
                        layers.entry(painter.layer_id()).mutate_shape(idx, |shape| {
                            shape.transform_after_tessellation = drawn.mesh_transform;
                        });
                    });
                }
            }
            if let Some(at) = drawn.point {
                point_shape(painter, at, color(id), DEPENDENT_POINT_RADIUS);
            }
            // An ellipse smaller than a pixel: a dot of the stroke width.
            if let Some(at) = drawn.dot {
                painter.circle_filled(at, 0.5 * line_width(c, id, CURVE_WIDTH), color(id));
            }
            let positions = if drawn.line_labels == [None; 2] {
                [drawn.label, None]
            } else {
                drawn.line_labels
            };
            for pos in positions.into_iter().flatten() {
                labels.push(label(
                    id,
                    Cow::Borrowed(c.label(id)),
                    pos,
                    color(id),
                    Align2::LEFT_BOTTOM,
                ));
            }
        }
    }
    for &id in &ids {
        if let Some((a, b, k)) = c.value(id).unit_line() {
            let d = a * mx + b * my + k;
            let (fx, fy) = (mx - a * d, my - b * d);
            let ends = [
                p(fx - reach * b, fy + reach * a),
                p(fx + reach * b, fy - reach * a),
            ];
            if !ends.iter().all(|p| p.is_finite()) {
                continue;
            }
            line(id, ends);
            if let Some(entry) = labelpos::line_entry(screen(fx, fy), (b, a), w, h) {
                let pos = labelpos::line_label(entry, w, h, 24.0, 12.0);
                labels.push(label(
                    id,
                    Cow::Borrowed(c.label(id)),
                    pos,
                    color(id),
                    Align2::CENTER_CENTER,
                ));
            }
        }
    }
    for &id in &ids {
        // A ray: a half-line from its start point along (b, -a).
        if let Value::Ray { x, y, a, b, .. } = c.value(id) {
            let len = a.hypot(b);
            if !(len > 0.0 && x.is_finite() && y.is_finite()) {
                continue;
            }
            let far = (reach + (x - mx).hypot(y - my)) / len;
            line(id, [p(x, y), p(x + far * b, y - far * a)]);
            let s = screen(x, y);
            let entry = if in_rect(s) {
                Some(labelpos::Entry {
                    x: s.0,
                    y: s.1,
                    dx: b / len,
                    dy: a / len,
                })
            } else {
                labelpos::line_entry(s, (b, a), w, h)
            };
            if let Some(e) = entry {
                let pos = labelpos::line_label(e, w, h, 24.0, 12.0);
                labels.push(label(
                    id,
                    Cow::Borrowed(c.label(id)),
                    pos,
                    color(id),
                    Align2::CENTER_CENTER,
                ));
            }
        }
    }
    for &id in &ids {
        if let Value::Segment { x1, y1, x2, y2 } = c.value(id) {
            if ![x1, y1, x2, y2].iter().all(|v| v.is_finite()) {
                continue;
            }
            let [a, b] = [p(x1, y1), p(x2, y2)];
            let props = c.appearance(id);
            let ends = segment_ends(props.segment_ends, saved_ends(id));
            line(id, appearance::trimmed_segment(a, b, curve(id), ends));
            let marks = segment_decoration(props.decoration, saved_decoration(id));
            if ends != [None; 2] || marks != 0 {
                appearance::segment_marks(painter, a, b, curve(id), ends, marks);
            }
            let pos = labelpos::segment_label(screen(x1, y1), screen(x2, y2), 12.0);
            labels.push(label(
                id,
                Cow::Borrowed(c.label(id)),
                pos,
                color(id),
                Align2::CENTER_CENTER,
            ));
        }
    }
    for &id in &ids {
        // A vector: an arrow from its start point (the origin if it has none).
        let (Value::Vector { x, y }, Some((x0, y0))) = (c.value(id), vector_start(c, id)) else {
            continue;
        };
        if !(x.is_finite() && y.is_finite()) {
            continue;
        }
        let (from, to) = (p(x0, y0), p(x0 + x, y0 + y));
        paint_vector(id, from, to);
        let pos = labelpos::segment_label(screen(x0, y0), screen(x0 + x, y0 + y), 12.0);
        labels.push(label(
            id,
            Cow::Borrowed(c.label(id)),
            pos,
            color(id),
            Align2::CENTER_CENTER,
        ));
    }
    if c.has_loci() {
        // The inside of a filled locus lies under its stroke: its runs,
        // closed, as one path.
        for &id in &ids {
            let Some((fill, opacity)) = matches!(c.value(id), Value::Locus { .. })
                .then(|| interior(id))
                .flatten()
            else {
                continue;
            };
            let Some(locus) = c.locus(id).filter(|l| l.defined) else {
                continue;
            };
            let mut runs: Vec<Vec<fill::Point>> = Vec::new();
            locus_runs(&locus.points, p, rect, &mut Vec::new(), |run| {
                let local = |at: &Pos2| (f64::from(at.x - origin.x), f64::from(at.y - origin.y));
                runs.push(run.iter().map(local).collect());
            });
            if let Some(region) = fill::Region::path(runs) {
                paint_region(id, region, &fill, opacity);
            }
        }
        paint_loci(
            painter,
            c,
            &ids,
            (t, rect),
            stroke_color,
            line_type,
            scene.generation,
        );
        // `DrawLocus.update`: the label of a defined locus
        for &id in &ids {
            let Some(locus) = matches!(c.value(id), Value::Locus { .. })
                .then(|| c.locus(id))
                .flatten()
                .filter(|l| l.defined)
            else {
                continue;
            };
            if let Some(pos) = locus_label::anchor(&locus.points, screen, f64::from(label_font())) {
                labels.push(label(
                    id,
                    Cow::Borrowed(c.label(id)),
                    pos,
                    color(id),
                    Align2::LEFT_BOTTOM,
                ));
            }
        }
        // A slope field with arrows: the window's choice, else the saved
        // `<lineStyle drawArrow="true">`.
        for &id in &ids {
            let arrows = arrows::is_slope_field(c, id)
                && c.appearance(id)
                    .draw_arrows
                    .or_else(|| saved_line(id).and_then(|line| line.draw_arrow))
                    == Some(true);
            let Some(locus) = c.locus(id).filter(|l| arrows && l.defined) else {
                continue;
            };
            let stroke = Stroke::new(line_width(c, id, CURVE_WIDTH), stroke_color(id));
            // two strokes a head, without a buffer of its own
            for head in arrows::heads(&locus.points) {
                let [a, tip, b] = head.map(|(x, y)| p(x, y));
                painter.line_segment([a, tip], stroke);
                painter.line_segment([tip, b], stroke);
            }
        }
    }
    for &id in &ids {
        // A pen stroke: its subpaths with round ends; a lone point is the
        // round cap of the pen. It has no label (`isLabelVisible` is false).
        let (Value::PenStroke { .. }, Some(stroke)) = (c.value(id), c.stroke(id)) else {
            continue;
        };
        for run in stroke.runs(STROKE_STEPS) {
            let points: Vec<Pos2> = run.iter().map(|&(x, y)| p(x, y)).collect();
            if points.iter().any(|q| !q.is_finite()) {
                continue;
            }
            match points.as_slice() {
                [at] => {
                    painter.circle_filled(
                        *at,
                        line_width(c, id, CURVE_WIDTH) / 2.0,
                        stroke_color(id),
                    );
                }
                _ => {
                    outline(id, points, false);
                }
            }
        }
    }

    let mut has_text = false;
    let mut formulas = None;
    for &id in &ids {
        let value = c.value(id);
        if c.kind(id) == Kind::Number && c.is_function_area(id) {
            let xmin = t.screen_to_world(-NEAR, 0.0).0;
            let xmax = t.screen_to_world(w + NEAR, 0.0).0;
            let window = [xmin, xmax];
            let fill = interior(id);
            let map = |(x, y): (f64, f64)| {
                let (x, y) = screen(x, y);
                (x.clamp(-NEAR, w + NEAR), y.clamp(-NEAR, h + NEAR))
            };
            let draw_area = |world: &[(f64, f64)]| {
                let points: Vec<_> = world.iter().copied().map(map).collect();
                if let Some((fill, opacity)) = &fill {
                    if let Some(region) = fill::Region::closed(points.clone()) {
                        paint_region(id, region, fill, *opacity);
                    }
                }
                if c.drawing_style(id).line_thickness > 0 {
                    outline(
                        id,
                        points
                            .into_iter()
                            .map(|(x, y)| origin + vec2(x as f32, y as f32))
                            .collect(),
                        true,
                    );
                }
            };
            // The reference paints nothing of an area outside the view.
            let on_canvas = |world: &[(f64, f64)]| {
                let points: Vec<_> = world.iter().map(|&(x, y)| screen(x, y)).collect();
                geo_app_core::hit::path_meets_view(&points, (w, h))
            };
            if let Some(([a, b], f, g)) = c.integral_area(id) {
                if a <= xmax && b >= xmin {
                    let frame = geo_kernel::plot::Frame::fit(t.view(), w, h);
                    let contour = geo_kernel::plot::area::integral(c, id, &frame);
                    if let Some(contour) = &contour {
                        draw_area(contour);
                    }
                    if c.drawing_style(id).show_label
                        && contour.is_none_or(|contour| on_canvas(&contour))
                    {
                        if let Some(at) = integral_label(c, ([a, b], f, g), t, (w, h)) {
                            labels.push(label(
                                id,
                                Cow::Borrowed(c.label(id)),
                                at,
                                color(id),
                                Align2::LEFT_BOTTOM,
                            ));
                        }
                    }
                }
            } else if let Some(sum) = c.sum_area(id) {
                let mut shown = false;
                geo_kernel::plot::area::sum(c, id, window, |world| {
                    draw_area(&world);
                    shown |= on_canvas(&world);
                });
                let [a, b] = sum.bounds;
                if c.drawing_style(id).show_label && shown {
                    let (x, y) = screen(a.midpoint(b), 0.0);
                    labels.push(label(
                        id,
                        Cow::Borrowed(c.label(id)),
                        ((x + 0.5).floor() - 6.0, y.trunc() - f64::from(label_font())),
                        color(id),
                        Align2::LEFT_BOTTOM,
                    ));
                }
            }
            continue;
        }
        if let Some(turtle) = c.turtle(id) {
            let saved = scene.palette.imported_style(id);
            let picture = geo_app_core::fill::image(c, saved, id).or_else(|| {
                saved?
                    .widget_icon
                    .clone()
                    .map(|(_, icon)| FillImage::Raster(icon))
            });
            turtle::paint(painter, rect, turtle, picture.as_ref(), screen);
            continue;
        }
        if let Value::Point { x, y } = value {
            if !(x.is_finite() && y.is_finite()) {
                continue;
            }
            let props = c.appearance(id);
            let saved = scene.palette.imported_style(id);
            let center = p(x, y);
            if props.show_trimmed.or_else(|| saved?.show_trimmed) == Some(true)
                && rect.expand(trimmed::RADIUS as f32).contains(center)
                && c.is_intersection(id)
            {
                let clip_fill = |path: Id,
                                 region: fill::Region,
                                 fill: &geo_app_core::fill::Fill,
                                 opacity: f64| {
                    let inverse = fill.inverse && geo_app_core::fill::is_inverse_fillable(c, path);
                    let triangles = trimmed::fill_triangles(center - origin, &region, inverse);
                    fill::paint(painter, &anchor, &triangles, &look(path, fill, opacity));
                };
                for path in c.inputs(id).take(2) {
                    // Built-in axes have no separate drawable in EuclidianDraw.
                    // Their ids also lie outside the scene's palette and layers.
                    if path.index() >= c.len() || (scene.visible)(path) {
                        continue;
                    }
                    let value = c.value(path);
                    let ends = match value {
                        Value::Segment { x1, y1, x2, y2 } => Some([p(x1, y1), p(x2, y2)]),
                        Value::Ray {
                            x: sx, y: sy, a, b, ..
                        } => {
                            let far = (reach + (sx - mx).hypot(sy - my)) / a.hypot(b);
                            Some([p(sx, sy), p(sx + far * b, sy - far * a)])
                        }
                        _ => value.unit_line().map(|(a, b, k)| {
                            let d = a * x + b * y + k;
                            let (fx, fy) = (x - a * d, y - b * d);
                            [
                                p(fx - reach * b, fy + reach * a),
                                p(fx + reach * b, fy - reach * a),
                            ]
                        }),
                    };
                    if let Some(ends) = ends {
                        if let Some(chord) = trimmed::segment(center, ends) {
                            line(path, chord);
                        }
                    } else if let Value::Circle { cx, cy, r } = value {
                        if let Some((fill, opacity)) = interior(path) {
                            if let Some(region) = fill::Region::circle((cx, cy, r), t, bounds) {
                                clip_fill(path, region, &fill, opacity);
                            }
                        }
                        let points = dash::ellipse(
                            p(cx, cy),
                            (r * t.xscale()) as f32,
                            (r * t.yscale()) as f32,
                        );
                        trimmed::path(
                            center,
                            points.iter().copied().chain(points.first().copied()),
                            |run| {
                                outline(path, run, false);
                            },
                        );
                    } else if is_curve(path) {
                        let curves = curves.get_or_insert_with(|| {
                            crate::curves::Curves::new(painter, rect, t, scene.generation)
                        });
                        if let Some(drawn) = curves.get(c, path, stroke_color(path)) {
                            if let Some((fill, opacity)) = interior(path) {
                                for region in
                                    curve_regions(c, path, drawn.paths(), origin, t, bounds)
                                {
                                    clip_fill(path, region, &fill, opacity);
                                }
                            }
                            for run in drawn.paths() {
                                trimmed::path(center, run, |run| outline(path, run, false));
                            }
                        }
                    }
                }
            }
            let radius =
                style::point_radius(c, saved.and_then(|saved| saved.point_size), id) as f32;
            appearance::point(
                painter,
                center,
                color(id),
                radius,
                props
                    .point_style
                    .or_else(|| saved?.point_style)
                    .unwrap_or(0),
            );
            let (sx, sy) = screen(x, y);
            labels.push(label(
                id,
                Cow::Borrowed(c.label(id)),
                (sx + 6.0, sy - 6.0),
                color(id),
                Align2::LEFT_BOTTOM,
            ));
        } else if value == Value::Text {
            has_text = true;
        } else if let Value::Number(value) = value {
            if let Some(slider) =
                c.slider_geometry(id, (t.xscale(), t.yscale()), |(x, y)| screen(x, y))
            {
                let pos = |(x, y): (f64, f64)| origin + vec2(x as f32, y as f32);
                let col = color(id);
                let knob = pos(slider.knob);
                let radius = slider.radius as f32;
                let props = c.appearance(id);
                let track = props
                    .slider_track_color
                    .or_else(|| {
                        let saved = scene.palette.imported_style(id)?.background;
                        saved.map(|[r, g, b, _]| [r, g, b])
                    })
                    .map_or(col, |[r, g, b]| Color32::from_rgb(r, g, b));
                let thickness = line_width(c, id, 25.0 / 3.0);
                painter.line_segment(
                    [pos(slider.start), pos(slider.end)],
                    Stroke::new(thickness, line_color(id, track)),
                );
                if scene.hovered == Some(id) || scene.is_selected(id) {
                    painter.circle_filled(knob, radius + 4.0, col.gamma_multiply(0.25));
                }
                // The outlined knob uses two filled discs so the tessellator
                // can draw both from its atlas at normal slider sizes.
                let rim = theme::POINT_RING.gamma_multiply(col.a() as f32 / 255.0);
                painter.circle_filled(knob, radius + 0.5, rim);
                painter.circle_filled(knob, radius - 0.5, col);
                if c.drawing_style(id).show_label {
                    labels.push(label(
                        id,
                        c.slider_label(id, value),
                        slider.label_anchor(),
                        col,
                        Align2::LEFT_BOTTOM,
                    ));
                }
            } else if let Some(triangle) = slope::triangle(c, id, (t.xscale(), t.yscale()), screen)
            {
                // `DrawSlope.draw`: the fill, the outline, the label right
                // of the vertical side and the size under the horizontal one.
                if let Some((fill, opacity)) = interior(id) {
                    if let Some(region) = fill::Region::closed(triangle.corners.to_vec()) {
                        paint_region(id, region, &fill, opacity);
                    }
                }
                let corners: Vec<Pos2> = triangle
                    .corners
                    .iter()
                    .map(|&(x, y)| origin + vec2(x as f32, y as f32))
                    .collect();
                if c.drawing_style(id).line_thickness > 0 {
                    outline(id, corners, true);
                }
                if c.drawing_style(id).show_label {
                    let col = color(id);
                    let [(x, y), (right, _), (_, top)] = triangle.corners;
                    let saved = scene.palette.imported_style(id);
                    let mode = c
                        .appearance(id)
                        .label_mode()
                        .or_else(|| saved?.label_mode)
                        .unwrap_or_else(|| default_label_mode(c, id));
                    let text = match slope::label(c, id, &triangle, mode) {
                        Some(text) => Cow::Owned(text),
                        None => Cow::Owned(
                            object_label(
                                c,
                                id,
                                Cow::Borrowed(c.label(id)),
                                saved.and_then(|s| s.label_mode),
                                saved.map(|s| s.caption.as_str()),
                            )
                            .into_owned(),
                        ),
                    };
                    labels.push(label(
                        id,
                        text,
                        (right.trunc() + 5.0, (y + (top - y) / 2.0 + 6.0).trunc()),
                        col,
                        Align2::LEFT_BOTTOM,
                    ));
                    painter.text(
                        origin
                            + vec2(
                                ((x + right) / 2.0).trunc() as f32,
                                (y + f64::from(label_font()) + 2.0).trunc() as f32,
                            ),
                        Align2::LEFT_BOTTOM,
                        triangle.size.to_string(),
                        FontId::proportional(label_font()),
                        col,
                    );
                }
            }
        } else if let Value::FunctionNVar | Value::Function = value {
            // A Boolean function of one variable is a region as well
            // (`DrawInequality`).
            if c.is_plane_inequality(id) || c.line_inequality(id).is_some() {
                let saved = scene.palette.imported_style(id);
                // `showOnAxis`: only its intervals on the x-axis
                let on_axis = c.line_inequality(id) == Some(false)
                    && geo_app_core::properties::file_tag(c, saved, id, "showOnAxis", "val")
                        == Some("true");
                let kept =
                    regions.get_or_insert_with(|| inequality::Kept::new(painter, rect, t, scene));
                let Some(drawing) = kept.region(c, id, on_axis) else {
                    continue;
                };
                // The area the drawing was made for: until it is made again
                // it moves with the view.
                let frame = drawing.frame;
                let place = |sx, sy| {
                    let (x, y) = frame.screen_to_world(sx, sy);
                    p(x, y)
                };
                // `DrawInequality`: the region in the fill of the object, at
                // `DEFAULT_INEQUALITY_ALPHA` unless the file or the dialog
                // set another.
                if on_axis {
                    let axis = &drawing.axis;
                    let width = line_width(c, id, CURVE_WIDTH);
                    let radius = width * 2.0;
                    let stroke = Stroke::new(width, color(id));
                    let y = p(0.0, 0.0).y;
                    let at = |x: f64| Pos2::new(place(x, 0.0).x, y);
                    if width > 0.0 {
                        for &[(left, start), (right, end)] in &axis.runs {
                            let mut a = at(left);
                            let mut b = at(right);
                            a.x += if start { radius } else { 0.0 };
                            b.x -= if end { radius } else { 0.0 };
                            if a.x < b.x {
                                styled_path(painter, vec![a, b], stroke, line_type(id));
                            }
                        }
                        for &(x, closed) in &axis.endpoints {
                            let fill = if closed {
                                stroke.color
                            } else {
                                Color32::TRANSPARENT
                            };
                            painter.circle(at(x), radius, fill, stroke);
                        }
                    }
                    continue;
                }
                let opacity = c
                    .dynamic_fill_opacity(id)
                    .or(c.appearance(id).fill_opacity)
                    .or_else(|| saved.and_then(|s| s.alpha))
                    .unwrap_or(INEQUALITY_OPACITY)
                    .clamp(0.0, 1.0);
                let mut triangles = Vec::new();
                for polygon in &drawing.fill {
                    let at = |(x, y)| {
                        let q = place(x, y);
                        let q = q - origin;
                        (f64::from(q.x), f64::from(q.y))
                    };
                    let a = at(polygon[0]);
                    triangles.extend(polygon[1..].windows(2).map(|p| [a, at(p[0]), at(p[1])]));
                }
                if let Some(of_y) = c.line_inequality(id) {
                    let width = line_width(c, id, CURVE_WIDTH);
                    if width > 0.0 {
                        let stroke = Stroke::new(width, color(id));
                        for &(at, closed) in &drawing.axis.endpoints {
                            let points = if of_y {
                                [place(0.0, at), place(frame.width(), at)]
                            } else {
                                [place(at, 0.0), place(at, frame.height())]
                            };
                            appearance::line(
                                painter,
                                points,
                                stroke,
                                // `DrawInequality1Var`: the border is dashed
                                // for a strict inequality and full otherwise,
                                // whatever line type the object has.
                                if closed { 0 } else { 10 },
                            );
                        }
                    }
                } else {
                    let width = line_width(c, id, CURVE_WIDTH);
                    if width > 0.0 {
                        let stroke = Stroke::new(width, stroke_color(id));
                        for (path, strict) in &drawing.borders {
                            if let [(x1, y1), (x2, y2)] = path.as_slice() {
                                dash::inequality_border(
                                    painter,
                                    [place(*x1, *y1), place(*x2, *y2)],
                                    stroke,
                                    *strict,
                                );
                            } else {
                                let points = path.iter().map(|&(x, y)| place(x, y)).collect();
                                styled_path(painter, points, stroke, if *strict { 10 } else { 0 });
                            }
                        }
                    }
                }
                if let Some(fill) =
                    geo_app_core::fill::fill(c, saved, id).filter(|f| f.paints(opacity))
                {
                    fill::paint(painter, &anchor, &triangles, &look(id, &fill, opacity));
                }
            }
        } else if matches!(value, Value::List { .. }) && dropdown::is_drop_down(c, id) {
            let label = c.drawing_style(id).show_label.then(|| {
                let saved = scene.palette.imported_style(id);
                object_label(
                    c,
                    id,
                    Cow::Borrowed(c.label(id)),
                    saved.and_then(|s| s.label_mode),
                    saved.map(|s| s.caption.as_str()),
                )
            });
            let disabled = widget::is_disabled(c, &scene.palette, id, color(id));
            let frame = dropdown::Frame {
                origin,
                // `getAbsoluteScreenLocX`: its start point, else its label offset
                at: geo_app_core::start_point::drop_down(c, id)
                    .or_else(|| (scene.label_offset)(id))
                    .unwrap_or_default(),
                color: if disabled {
                    widget::NEUTRAL_500
                } else {
                    color(id)
                },
                background: scene.palette.text_background(id),
                disabled,
                look: geo_app_core::widget::Look::of(c, scene.palette.imported_style(id), id),
                base_font: label_font(),
                label: label.as_deref(),
            };
            // the box takes the clicks that open the list
            if let Some(bounds) = dropdown::paint(painter, c, id, &frame) {
                if let Some(rects) = scene.input_box_rects.filter(|_| rect.intersects(bounds)) {
                    rects.borrow_mut().push((id, bounds.core()));
                }
            }
        } else if let Value::List { .. } = value {
            use std::ops::ControlFlow;
            if let Some(list) = c.elements(id).filter(|_| *list_items_left > 0) {
                // `GeoList` hands its fill and its decoration to the
                // members it draws itself.
                let inside = interior(id);
                let marks = segment_decoration(c.appearance(id).decoration, saved_decoration(id));
                // and its point style (`GeoList.setPointSize`)
                let member_point = {
                    let props = c.appearance(id);
                    let saved = scene.palette.imported_style(id);
                    (
                        props
                            .point_size
                            .or_else(|| saved?.point_size)
                            .map_or(FREE_POINT_RADIUS, |size| size.clamp(1, 9) as f32),
                        props
                            .point_style
                            .or_else(|| saved?.point_style)
                            .unwrap_or(0),
                    )
                };
                let angle_style =
                    geo_app_core::properties::file_tags(c, scene.palette.imported_style(id), id)
                        .list_angle_style();
                let mut text_look = None;
                let strong = scene.is_selected(id);
                let marked = strong || scene.hovered == Some(id);
                list.canvas_members(c, list_items_left, |member| {
                    if member.object.is_some() {
                        return ControlFlow::Continue(());
                    }
                    if let Some(content) = member.text().filter(|s| !s.is_empty()) {
                        // DrawText.updateLabelPosition: a list literal has no
                        // start point, so all its texts share the view origin.
                        let (x, y) = screen(0.0, 0.0);
                        let anchor = origin + vec2(x.trunc() as f32, y.trunc() as f32);
                        if !anchor.is_finite() || anchor.x > rect.right() {
                            return ControlFlow::Continue(());
                        }
                        let look = text_look.get_or_insert_with(|| {
                            geo_app_core::widget::Look::of(c, scene.palette.imported_style(id), id)
                        });
                        let style = geo_kernel::kernel::text::TextPresentation {
                            size: look.multiplier,
                            serif: look.serif,
                            bold: look.bold,
                            italic: look.italic,
                            ..Default::default()
                        };
                        let layout = text::Layout::new(
                            painter,
                            content,
                            style.drawing_size(label_font()),
                            style.serif,
                            style.bold,
                            style.italic,
                        );
                        let at = layout.at(anchor, style);
                        let bounds = Rect::from_min_size(at, layout.galley.size());
                        if rect.intersects(bounds) {
                            if let Some(rects) = scene.text_rects {
                                rects
                                    .borrow_mut()
                                    .push((id, bounds.translate(-origin.to_vec2()).core()));
                            }
                            painter.galley(at, layout.galley, color(id));
                            if marked {
                                text::paint_highlight(painter, bounds, color(id), strong);
                            }
                        }
                        return ControlFlow::Continue(());
                    }
                    if let Some(angle) = member.angle(c) {
                        paint_angle(id, angle.with_style(angle_style), None);
                        return ControlFlow::Continue(());
                    }
                    match member.value {
                        Value::Point { x, y } => {
                            let pos = p(x, y);
                            if rect.expand(member_point.0).contains(pos) {
                                let (radius, style) = member_point;
                                appearance::point(painter, pos, color(id), radius, style);
                            }
                        }
                        Value::Vector { x, y } => {
                            paint_vector(id, p(0.0, 0.0), p(x, y));
                        }
                        Value::Circle { cx, cy, r } => {
                            if let Some((fill, opacity)) = &inside {
                                if let Some(region) = fill::Region::circle((cx, cy, r), t, bounds) {
                                    paint_region(id, region, fill, *opacity);
                                }
                            }
                            let stroke = (curve(id), line_type(id));
                            paint_circle(
                                painter,
                                rect,
                                t,
                                (cx, cy, r),
                                stroke,
                                Color32::TRANSPARENT,
                                &mut |_| {},
                            );
                        }
                        Value::Conic { .. } => {
                            if let Some(conic) = member.conic(c) {
                                if let Some((fill, opacity)) = &inside {
                                    if let Some(region) = fill::Region::ellipse(&conic, t, bounds) {
                                        paint_region(id, region, fill, *opacity);
                                    }
                                }
                                let frame = geo_kernel::plot::Frame::fit(t.view(), w, h);
                                let plot = geo_kernel::plot::conic::plot(&conic, &frame);
                                let place = |(x, y)| {
                                    let (wx, wy) = frame.screen_to_world(x, y);
                                    p(wx, wy)
                                };
                                for path in plot.paths {
                                    outline(id, path.into_iter().map(place).collect(), false);
                                }
                                if let Some(at) = plot.point {
                                    point_shape(
                                        painter,
                                        place(at),
                                        color(id),
                                        DEPENDENT_POINT_RADIUS,
                                    );
                                }
                                if let Some(at) = plot.dot {
                                    painter.circle_filled(place(at), 0.5 * CURVE_WIDTH, color(id));
                                }
                            }
                        }
                        Value::Segment { .. } => {
                            if let Some(ends) = member.straight_endpoints(t.view()) {
                                let [a, b] = ends.map(|(x, y)| p(x, y));
                                line(id, [a, b]);
                                if marks != 0 {
                                    appearance::segment_marks(
                                        painter,
                                        a,
                                        b,
                                        curve(id),
                                        [None; 2],
                                        marks,
                                    );
                                }
                            }
                        }
                        // a polygon or polyline `Sequence` copied, with a gap
                        // at an undefined vertex
                        Value::Polygon { .. } | Value::PolyLine { .. } => {
                            let Some(vertices) = member.vertices() else {
                                return ControlFlow::Continue(());
                            };
                            let closed = matches!(member.value, Value::Polygon { .. });
                            if closed && vertices.iter().all(Option::is_some) {
                                let pts: Vec<(f64, f64)> = vertices
                                    .iter()
                                    .flatten()
                                    .map(|&(x, y)| t.world_to_screen(x, y))
                                    .collect();
                                if let Some((fill, opacity)) = &inside {
                                    if let Some(region) = fill::Region::closed(pts.clone()) {
                                        paint_region(id, region, fill, *opacity);
                                    }
                                }
                                let points = pts
                                    .iter()
                                    .map(|&(x, y)| origin + vec2(x as f32, y as f32))
                                    .collect();
                                outline(id, points, true);
                            } else {
                                let mut run: Vec<Pos2> = Vec::new();
                                for v in vertices.iter().copied().chain([None]) {
                                    match v {
                                        Some((x, y)) => run.push(p(x, y)),
                                        None if run.len() >= 2 => {
                                            outline(id, std::mem::take(&mut run), false);
                                        }
                                        None => run.clear(),
                                    }
                                }
                            }
                        }
                        Value::Arc { .. } | Value::Sector { .. } => {
                            let Some(part) = member.part() else {
                                return ControlFlow::Continue(());
                            };
                            if let Some((fill, opacity)) = &inside {
                                if let Some(region) = fill::Region::part(&part, t, bounds) {
                                    paint_region(id, region, fill, *opacity);
                                }
                            }
                            let frame = geo_kernel::plot::Frame::fit(t.view(), w, h);
                            let place = |q: Pos2| {
                                let (wx, wy) =
                                    frame.screen_to_world(f64::from(q.x), f64::from(q.y));
                                p(wx, wy)
                            };
                            for path in crate::curves::parts::plot(&part, &frame, 0.0) {
                                outline(id, path.into_iter().map(place).collect(), false);
                            }
                        }
                        Value::Curve { .. } => {
                            let frame = geo_kernel::plot::Frame::fit(t.view(), w, h);
                            for path in member.curve_paths(c, &frame) {
                                let points: Vec<_> = path
                                    .into_iter()
                                    .map(|(x, y)| {
                                        let (wx, wy) = frame.screen_to_world(x, y);
                                        screen(wx, wy)
                                    })
                                    .collect();
                                if let Some((fill, opacity)) = &inside {
                                    if let Some(region) = fill::Region::closed(points.clone()) {
                                        paint_region(id, region, fill, *opacity);
                                    }
                                }
                                outline(
                                    id,
                                    points
                                        .into_iter()
                                        .map(|(x, y)| origin + vec2(x as f32, y as f32))
                                        .collect(),
                                    false,
                                );
                            }
                        }
                        Value::Function => {
                            let frame = geo_kernel::plot::Frame::fit(t.view(), w, h);
                            for path in member.curve_paths(c, &frame) {
                                let points = path
                                    .into_iter()
                                    .map(|(sx, sy)| {
                                        let (x, y) = frame.screen_to_world(sx, sy);
                                        p(x, y)
                                    })
                                    .collect();
                                outline(id, points, false);
                            }
                        }
                        _ => {
                            if let Some(ends) = member.straight_endpoints(t.view()) {
                                line(id, ends.map(|(x, y)| p(x, y)));
                            }
                        }
                    }
                    ControlFlow::Continue(())
                });
            }
        } else if let Value::InputBox = value {
            has_text |= !c.input_box_caption(id).is_empty();
            // `DrawInputBox`: the saved font, alignment and background.
            let saved = scene.palette.imported_style(id);
            let look = geo_app_core::widget::Look::of(c, saved, id);
            let place = look.input_field(c, saved, id, t);
            let [x, y, width, height] = place.rect.map(|v| v as f32);
            let field = Rect::from_min_size(origin + vec2(x, y), vec2(width, height));
            if rect.intersects(field) {
                if let Some(rects) = scene.input_box_rects {
                    rects.borrow_mut().push((id, field.core()));
                }
                let wrong = c
                    .input_box_temporary_text(id)
                    .is_some_and(|text| !text.trim().is_empty());
                let disabled = widget::is_disabled(c, &scene.palette, id, color(id));
                let background = if wrong {
                    Some(widget::WRONG_BACKGROUND)
                } else {
                    // `GeoInputBox.setBackgroundColor` leaves the opacity out
                    let background = scene.palette.text_background(id);
                    background.map(|[r, g, b, _]| [r, g, b, 255])
                };
                let (fill, border) = widget::frame(background, disabled);
                widget::paint_frame(painter, field, 0.0, fill, border, wrong);
                let foreground = if disabled {
                    widget::NEUTRAL_500
                } else {
                    color(id)
                };
                if let Some(formula) = place.formula {
                    let cache =
                        formulas.get_or_insert_with(|| crate::latex::FormulaCache::new(painter));
                    let drawn = cache.get_with_serif(
                        painter,
                        &formula.source,
                        look.input_font_size().round() as f32,
                        geo_latex::Style::Display,
                        geo_latex::Face::default(),
                        look.serif,
                    );
                    let [left, width] = formula.clip.map(|v| v as f32);
                    let mut clip = painter.clip_rect();
                    clip.min.x = clip.min.x.max(origin.x + left);
                    clip.max.x = clip.max.x.min(origin.x + left + width);
                    let [x, y] = formula.at.map(|v| v as f32);
                    drawn.paint(
                        &painter.with_clip_rect(clip),
                        origin + vec2(x, y),
                        foreground,
                    );
                } else {
                    let text = geo_app_core::widget::input_box_draft(c, saved, id).map_or_else(
                        || c.input_box_text(id),
                        |(display, _)| {
                            geo_kernel::kernel::control::bounded_input_box_text(display).into()
                        },
                    );
                    let size = label_font() * look.multiplier as f32;
                    widget::text(painter, field, &text, &look, size, foreground);
                }
            }
        } else if let Value::Bool(checked) = value {
            if let Some((x, y)) = c.checkbox_position(id) {
                use geo_kernel::kernel::control::{
                    CHECKBOX_HIT_SIZE, CHECKBOX_INSET, CHECKBOX_SIZE,
                };
                let size = CHECKBOX_SIZE as f32;
                let top = origin
                    + vec2(
                        x as f32 + CHECKBOX_INSET as f32,
                        y as f32 + CHECKBOX_INSET as f32,
                    );
                let bounds = Rect::from_min_size(top, vec2(size, size));
                let col = color(id);
                let fill = if checked { theme::ACCENT } else { theme::WHITE };
                painter.rect(
                    bounds,
                    0.0,
                    fill,
                    Stroke::new(1.0, col),
                    eframe::egui::StrokeKind::Inside,
                );
                if checked {
                    let stroke = Stroke::new(2.0, theme::WHITE);
                    let elbow = top + vec2(11.0, 18.0);
                    painter.line_segment([top + vec2(6.0, 13.0), elbow], stroke);
                    painter.line_segment([elbow, top + vec2(21.0, 8.0)], stroke);
                }
                if c.drawing_style(id).show_label {
                    if scene.palette.dynamic_caption(id).is_some() {
                        has_text = true;
                        continue;
                    }
                    let anchor = top + vec2(size + 9.0, size * 0.5);
                    // `DrawBoolean.update` takes the caption in every label mode.
                    let caption = c.checkbox_caption(id);
                    let (ox, oy) = (scene.label_offset)(id).unwrap_or_default();
                    let anchor = anchor + vec2(ox as f32, oy as f32);
                    let width = if let Some(source) =
                        geo_kernel::kernel::control::latex_caption(&caption)
                    {
                        let cache = formulas
                            .get_or_insert_with(|| crate::latex::FormulaCache::new(painter));
                        let formula = cache.get(
                            painter,
                            source,
                            label_font(),
                            geo_latex::Style::Display,
                            geo_latex::Face::default(),
                        );
                        formula.paint(painter, anchor - vec2(4.0, formula.size.y / 2.0), col);
                        formula.size.x
                    } else {
                        painter
                            .text(
                                anchor,
                                Align2::LEFT_CENTER,
                                caption.as_ref(),
                                FontId::proportional(label_font()),
                                col,
                            )
                            .width()
                    };
                    if let Some(rects) = scene.text_rects {
                        let extent = CHECKBOX_HIT_SIZE as f32;
                        let bounds = Rect::from_min_size(
                            Pos2::new(x as f32, y as f32),
                            vec2(extent + width, extent),
                        );
                        rects.borrow_mut().push((id, bounds.core()));
                    }
                }
            }
        }
    }
    if has_text {
        let texts = ids
            .iter()
            .copied()
            .filter(|&id| matches!(c.value(id), Value::Text | Value::InputBox | Value::Bool(_)));
        text::paint(painter, rect, c, t, texts, color, scene);
    }
    let font = FontId::proportional(label_font());
    let mut rects = scene.label_rects.map(RefCell::borrow_mut);
    for (id, text, (sx, sy), color, align) in labels {
        if !c.drawing_style(id).show_label {
            continue;
        }
        let kind = c.kind(id);
        let clamp = matches!(
            kind,
            Kind::Point
                | Kind::Line
                | Kind::Function
                | Kind::Curve
                | Kind::ImplicitCurve
                | Kind::Locus
        ) || geo_app_core::hit::is_slider(c, id);
        let (wf, hf) = (w as f32, h as f32);
        let near =
            |x: f32, y: f32| (-20.0..=wf + 20.0).contains(&x) && (-20.0..=hf + 20.0).contains(&y);
        let keep_on_screen = clamp && (kind == Kind::Locus || near(sx, sy));
        // `labelOffsetX/Y` of the object, added to where its label goes.
        let (sx, sy) = match (scene.label_offset)(id) {
            Some((ox, oy)) => {
                let (x, y) = (sx + ox as f32, sy + oy as f32);
                // `Drawable.addLabelOffset`: a place outside the view is
                // refused for an area, a chart and a slope.
                let refused = (kind == Kind::Polygon
                    || kind == Kind::Number && !geo_app_core::hit::is_slider(c, id))
                    && !((5.0..=wf - 15.0).contains(&x) && (15.0..=hf - 5.0).contains(&y));
                if refused {
                    (sx, sy)
                } else {
                    (x, y)
                }
            }
            None => (sx, sy),
        };
        if !keep_on_screen && !near(sx, sy) {
            continue;
        }
        // The slider formatter already applies its caption and file rounding,
        // a slope triangle its size.
        let text = if c.kind(id) == Kind::Number
            && (c.has_slider_bounds(id) || slope::measured(c, id).is_some())
            || geo_app_core::hit::is_slider(c, id)
        {
            text
        } else {
            let saved = scene.palette.imported_style(id);
            object_label(
                c,
                id,
                text,
                saved.and_then(|s| s.label_mode),
                saved.map(|s| s.caption.as_str()),
            )
        };
        // The text that stands for the caption (`Drawable.drawLabel`).
        let text = match scene.palette.dynamic_caption(id) {
            Some(caption) => Cow::Borrowed(caption),
            None => text,
        };
        let galley = painter.layout_no_wrap(text.into_owned(), font.clone(), color);
        let r = align.anchor_size(origin + vec2(sx, sy), galley.size());
        let r = if keep_on_screen
            || (matches!(kind, Kind::Ray | Kind::Segment) && r.intersects(rect))
        {
            fit_label(r, rect)
        } else {
            r
        };
        painter.galley(r.min, galley, color);
        if let Some(rects) = rects.as_mut() {
            rects.push((id, r.translate(-origin.to_vec2()).core()));
        }
    }
}

/// Keep the same rectangle for paint and label picking.
fn fit_label(label: Rect, view: Rect) -> Rect {
    let right = view.right() - label.width();
    let x = if right < view.left() {
        view.center().x - label.width() * 0.5
    } else {
        let inset = 3.0_f32.min((right - view.left()) * 0.5);
        label.left().clamp(view.left() + inset, right - inset)
    };
    let y = label
        .top()
        .clamp(view.top(), (view.bottom() - label.height()).max(view.top()));
    Rect::from_min_size(Pos2::new(x, y), label.size())
}

/// Where the vector `id` is drawn from: the start point the window or the
/// file gave it, else the kernel's (`DrawVector.updateStartPoint`).
fn vector_start(c: &Construction, id: Id) -> Option<(f64, f64)> {
    geo_app_core::start_point::vector(c, id).unwrap_or_else(|| vector::start(c, id))
}

/// The decoration of a segment (`<decoration type=>`): a dialog edit, else
/// what its file saved.
fn segment_decoration(edited: Option<u8>, saved: Option<i32>) -> u8 {
    edited
        .or_else(|| saved.and_then(|decoration| u8::try_from(decoration).ok()))
        .unwrap_or(0)
        .min(6)
}

/// The styles of the two ends of a segment: a dialog edit, else what its
/// file saved.
fn segment_ends(edited: [Option<u8>; 2], saved: [Option<u8>; 2]) -> [Option<u8>; 2] {
    std::array::from_fn(|i| edited[i].or(saved[i]))
}

/// The regions a fill covers on a conic, a conic part or a curve: the
/// ellipse of a circle or an ellipse (`DrawConic`), the segment of an arc
/// or the pie of a sector (`DrawConicPart`), and otherwise the plotted
/// polylines, closed, as one path. `paths` are the polylines on the screen.
fn curve_regions(
    c: &Construction,
    id: Id,
    paths: impl Iterator<Item = Vec<Pos2>>,
    origin: Pos2,
    t: &ViewTransform,
    bounds: fill::Bounds,
) -> Vec<fill::Region> {
    let local = |p: Pos2| (f64::from(p.x - origin.x), f64::from(p.y - origin.y));
    let closed = |paths: Vec<Vec<Pos2>>| {
        fill::Region::path(
            paths
                .into_iter()
                .map(|path| path.into_iter().map(local).collect())
                .collect(),
        )
        .into_iter()
        .collect()
    };
    let paths: Vec<Vec<Pos2>> = paths.collect();
    match c.value(id) {
        Value::Conic { .. } => match c.conic(id) {
            Some(d) if matches!(d.ty, ConicType::Hyperbola | ConicType::Parabola) => closed(paths),
            Some(d) => fill::Region::ellipse(&d, t, bounds).into_iter().collect(),
            None => Vec::new(),
        },
        Value::Arc { .. } | Value::Sector { .. } => c
            .arc(id)
            .and_then(|part| fill::Region::part(&part, t, bounds))
            .into_iter()
            .collect(),
        Value::Curve { .. } => closed(paths),
        _ => Vec::new(),
    }
}

/// Where the label of an integral goes: below the middle of the area on the
/// screen, or inside it when it lies between two functions
/// (`DrawIntegral.update`, `DrawIntegralFunctions.update`).
fn integral_label(
    c: &Construction,
    ([a, b], f, g): ([f64; 2], Id, Option<Id>),
    t: &ViewTransform,
    (w, h): (f64, f64),
) -> Option<(f64, f64)> {
    let (left, _) = t.screen_to_world(0.0, 0.0);
    let (right, _) = t.screen_to_world(w, 0.0);
    // five units of the world, and five pixels between two functions
    let pad = g.map_or(5.0, |_| 5.0 / t.xscale());
    let (a, b) = (a.max(left - pad), b.min(right + pad));
    let round = |v: f64| (v + 0.5).floor();
    let screen = |x, y| t.world_to_screen(x, y);
    let Some(g) = g else {
        let x = round(screen(a, 0.0).0.midpoint(screen(b, 0.0).0)) - 6.0;
        let y = screen(0.0, 0.0).1.trunc() - f64::from(label_font());
        return ((b - a).abs() > 1e-8).then_some((x, y));
    };
    // `toClippedScreenCoordX`, `toClippedScreenCoordY`
    let clip = |v: f64, size: f64| match round(v) {
        _ if v < 0.0 => -1.0,
        _ if v > size => size + 1.0,
        pixel => pixel,
    };
    let x = round(clip(screen(a, 0.0).0, w).midpoint(clip(screen(b, 0.0).0, w)));
    let at = t.screen_to_world(x, 0.0).0;
    let [front, back] = [f, g].map(|side| geo_kernel::plot::area::value(c, side, at));
    let y = clip(screen(0.0, front.midpoint(back)).1, h);
    y.is_finite().then_some((x, y))
}

fn object_label<'a>(
    c: &'a Construction,
    id: Id,
    base: Cow<'a, str>,
    saved_mode: Option<i32>,
    saved_caption: Option<&'a str>,
) -> Cow<'a, str> {
    use geo_kernel::kernel::control::resolve_label_mode;

    let appearance = c.appearance(id);
    let mode = match appearance.label_mode().or(saved_mode) {
        Some(mode) => mode,
        None if c.kind(id) == Kind::Number => default_label_mode(c, id),
        None => return base,
    };
    let caption = || {
        if let Some(raw) = appearance.caption.as_deref().or(saved_caption) {
            c.expand_caption(id, raw)
        } else {
            c.object_caption(id)
        }
    };
    let value = || match (c.kind(id), c.value(id)) {
        (Kind::Angle, Value::Number(radians)) => crate::describe::degrees(radians),
        _ => crate::describe::object_text(c, id),
    };
    let name = c.label(id);
    match resolve_label_mode(mode, i32::from(c.kind(id) == Kind::Angle)) {
        1 if c.kind(id) == Kind::Point => {
            Cow::Owned(format!("{}{}", crate::describe::point_sign(name), value()))
        }
        // `DrawParametricCurve.updateLabel`: a function or curve names its
        // variable before the value.
        1 => match variable_of_curve(c, id) {
            Some(variable) => Cow::Owned(format!("{name}({variable}) = {}", value())),
            None => Cow::Owned(format!("{name} = {}", value())),
        },
        2 => Cow::Owned(value()),
        3 => caption(),
        9 => Cow::Owned(format!("{} = {}", caption(), value())),
        _ => Cow::Borrowed(name),
    }
}

/// The variable a function or curve drawn by `DrawParametricCurve` names in
/// its label.
fn variable_of_curve(c: &Construction, id: Id) -> Option<&str> {
    match c.kind(id) {
        Kind::Function => c.function_variable(id),
        Kind::Curve => c.curve_parameter(id),
        _ => None,
    }
}

/// Draws a circle (an arc of it when it is too big for the painter) and
/// reports where its label goes.
fn paint_circle(
    painter: &Painter,
    rect: Rect,
    t: &ViewTransform,
    (cx, cy, r): (f64, f64, f64),
    (stroke, line_type): (Stroke, i32),
    fill: Color32,
    label: &mut dyn FnMut((f64, f64)),
) {
    let (w, h) = (rect.width() as f64, rect.height() as f64);
    let origin = rect.min;
    let in_rect = |s: (f64, f64)| s.0 >= 0.0 && s.0 <= w && s.1 >= 0.0 && s.1 <= h;
    // With the scales apart the circle is an ellipse of its own radius on
    // each axis (`DrawConic` draws it as an ellipse).
    let (rx, ry) = (r * t.xscale(), r * t.yscale());
    if !(rx.is_finite() && ry.is_finite() && cx.is_finite() && cy.is_finite()) {
        return;
    }
    let (sx, sy) = t.world_to_screen(cx, cy);
    if rx > arc::ARC_RADIUS || ry > arc::ARC_RADIUS {
        // Too big for the painter: draw the part near the area. The arc
        // test runs in the space where the ellipse is a circle of its
        // larger radius, with the smaller axis stretched onto it, so what
        // it finds visible is the ellipse's own arc.
        let (radius, k, vertical) = if rx >= ry {
            (rx, rx / ry, false)
        } else {
            (ry, ry / rx, true)
        };
        // The circle's centre: the axis that is stretched moves with it.
        let (stretch, w2, h2) = if vertical {
            (sx * k, w * k, h)
        } else {
            (sy * k, w, h * k)
        };
        let (ccx, ccy) = if vertical {
            (stretch, sy)
        } else {
            (sx, stretch)
        };
        let back = |(x, y): (f64, f64)| {
            if vertical {
                (x / k, y)
            } else {
                (x, y / k)
            }
        };
        let Some(pts) = arc::visible_arc(ccx, ccy, radius, w2, h2) else {
            return;
        };
        let pts: Vec<(f64, f64)> = pts.iter().map(|&p| back(p)).collect();
        let points: Vec<Pos2> = pts
            .iter()
            .map(|&(x, y)| origin + vec2(x as f32, y as f32))
            .collect();
        dash::path(painter, points, false, stroke, line_type);
        // Label on the arc point nearest to the upper right corner.
        let best = pts
            .iter()
            .filter(|&&(x, y)| x > 14.0 && x < w - 14.0 && y > 14.0 && y < h - 14.0)
            .max_by(|a, b| (a.0 - a.1).total_cmp(&(b.0 - b.1)));
        if let Some(&(x, y)) = best {
            let (ux, uy) = ((x - sx) / rx, (y - sy) / ry);
            let n = (ux * ux + uy * uy).sqrt().max(1e-9);
            label((x + 12.0 * ux / n, y + 12.0 * uy / n));
        }
        return;
    }
    let center = origin + vec2(sx as f32, sy as f32);
    // The stroke is centred on the ellipse. Epaint's EllipseShape
    // puts it entirely outside, separating the stroke from the fill.
    let diameter = 2.0 * vec2(rx as f32, ry as f32);
    let rim = Rect::from_center_size(center, diameter).expand(stroke.width / 2.0 + 1.0);
    if !dash::is_dashed(line_type) {
        if RASTER_DETAIL.get() {
            crate::raster::coverage::ellipse(painter, center, diameter / 2.0, fill, stroke);
        } else {
            painter.add(Shape::Ellipse(eframe::egui::epaint::EllipseShape::stroke(
                center,
                diameter / 2.0,
                stroke,
            )));
        }
    } else if !RASTER_DETAIL.get() {
        dash::path(
            painter,
            dash::ellipse(center, rx as f32, ry as f32),
            true,
            stroke,
            line_type,
        );
    } else if painter.clip_rect().intersects(rim) {
        let points = dash::ellipse_with_error(center, rx as f32, ry as f32, 0.03125);
        if fill != Color32::TRANSPARENT {
            painter.add(Shape::convex_polygon(points.clone(), fill, Stroke::NONE));
        }
        dash::path(painter, points, true, stroke, line_type);
    }
    // Prefer the upper right of the circle, then the other diagonals.
    for deg in [-45.0f64, -135.0, 45.0, 135.0] {
        let a = deg.to_radians();
        let pos = (sx + (rx + 12.0) * a.cos(), sy + (ry + 12.0) * a.sin());
        if in_rect(pos) {
            label(pos);
            break;
        }
    }
}

fn paint_highlight(painter: &Painter, rect: Rect, hl: Highlight, color: Color32, strong: bool) {
    let p = |x: f64, y: f64| rect.min + vec2(x as f32, y as f32);
    let alpha = if strong { 0.35 } else { 0.2 };
    let glow = Stroke::new(8.0, color.gamma_multiply(alpha));
    match hl {
        Highlight::Point { x, y } => {
            // A light disc with a ring, as the reference shows under the pointer.
            painter.circle(
                p(x, y),
                FREE_POINT_RADIUS + 5.0,
                color.gamma_multiply(alpha * 0.7),
                Stroke::new(1.0, color.gamma_multiply(0.6)),
            );
        }
        Highlight::Stroke { x1, y1, x2, y2 } => {
            painter.line_segment([p(x1, y1), p(x2, y2)], glow);
        }
    }
}

/// The highlight of a member that a list draws itself. Texts and angles draw
/// theirs with them.
fn paint_member_highlight(
    painter: &Painter,
    rect: Rect,
    c: &Construction,
    t: &ViewTransform,
    member: &geo_kernel::expr::CanvasMember<'_>,
    (color, strong): (Color32, bool),
) {
    let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
    let p = |(x, y): (f64, f64)| {
        let (x, y) = t.world_to_screen(x, y);
        rect.min + vec2(x as f32, y as f32)
    };
    let glow = Stroke::new(8.0, color.gamma_multiply(if strong { 0.35 } else { 0.2 }));
    let frame = geo_kernel::plot::Frame::fit(t.view(), w, h);
    let in_frame = |(x, y): (f64, f64)| p(frame.screen_to_world(x, y));
    let paths: Vec<Vec<Pos2>> = match member.value {
        Value::Point { .. } => {
            if let Some(hl) = highlight::of_value(&member.value, t, w, h) {
                paint_highlight(painter, rect, hl, color, strong);
            }
            return;
        }
        Value::Circle { cx, cy, r } => {
            let style = (glow, 0);
            let fill = Color32::TRANSPARENT;
            paint_circle(painter, rect, t, (cx, cy, r), style, fill, &mut |_| {});
            return;
        }
        Value::Conic { .. } => {
            let Some(conic) = member.conic(c) else {
                return;
            };
            let plot = geo_kernel::plot::conic::plot(&conic, &frame);
            let path = |path: Vec<(f64, f64)>| path.into_iter().map(in_frame).collect();
            plot.paths.into_iter().map(path).collect()
        }
        Value::Arc { .. } | Value::Sector { .. } => {
            let Some(part) = member.part() else {
                return;
            };
            let place = |q: Pos2| in_frame((f64::from(q.x), f64::from(q.y)));
            crate::curves::parts::plot(&part, &frame, 0.0)
                .into_iter()
                .map(|path| path.into_iter().map(place).collect())
                .collect()
        }
        Value::Curve { .. } | Value::Function => member
            .curve_paths(c, &frame)
            .into_iter()
            .map(|path| path.into_iter().map(in_frame).collect())
            .collect(),
        Value::Polygon { .. } | Value::PolyLine { .. } => {
            let vertices = member.vertices().unwrap_or_default();
            let mut paths: Vec<Vec<Pos2>> = vertices
                .split(Option::is_none)
                .map(|run| run.iter().flatten().copied().map(p).collect())
                .collect();
            // with every vertex defined a polygon is closed
            if let (Value::Polygon { .. }, [path]) = (&member.value, &mut paths[..]) {
                path.extend(path.first().copied());
            }
            paths
        }
        _ => {
            let ends = member.straight_endpoints(t.view());
            ends.map(|ends| ends.map(p).to_vec()).into_iter().collect()
        }
    };
    for path in paths.into_iter().filter(|path| path.len() > 1) {
        painter.add(Shape::line(path, glow));
    }
}

#[derive(Default)]
struct LocusCache {
    generation: u64,
    entries: HashMap<Id, LocusDrawing>,
    /// Tessellation borrows a run's points, so this allocation can be
    /// reused for every run and every rebuild of a drawing.
    run: Vec<Pos2>,
}

struct LocusDrawing {
    points: Weak<Vec<LocusPoint>>,
    view: ViewTransform,
    origin: Pos2,
    color: Color32,
    width: f32,
    pixels_per_point: f32,
    options: TessellationOptions,
    mesh: Arc<Mesh>,
}

fn paint_loci(
    painter: &Painter,
    c: &Construction,
    ids: &[Id],
    (view, rect): (&ViewTransform, Rect),
    color: impl Fn(Id) -> Color32,
    line_type: impl Fn(Id) -> i32,
    generation: u64,
) {
    let ctx = painter.ctx();
    let cache_id = crate::views::cache_id(ctx, "geo_loci");
    let cache = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<LocusCache>>>(cache_id)
            .clone()
    });
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    let LocusCache {
        generation: cached_generation,
        entries,
        run,
    } = &mut *cache;
    if *cached_generation != generation {
        entries.clear();
        *cached_generation = generation;
    }

    let pixels_per_point = ctx.pixels_per_point();
    let options = ctx.tessellation_options(|o| *o);
    let origin = rect.min;
    let place = |x, y| {
        let (sx, sy) = view.world_to_screen(x, y);
        origin + vec2(sx as f32, sy as f32)
    };
    for &id in ids {
        let Some(locus) = c.locus(id).filter(|l| l.defined) else {
            continue;
        };
        let color = color(id);
        let width = line_width(c, id, CURVE_WIDTH);
        let style = line_type(id);
        if dash::is_dashed(style) || VECTOR.get() {
            let stroke = Stroke::new(width, color);
            locus_runs(&locus.points, place, rect, run, |run| {
                match run.as_slice() {
                    [at] => {
                        painter.circle_filled(*at, width / 2.0, color);
                    }
                    _ => dash::path(painter, std::mem::take(run), false, stroke, style),
                }
            });
            continue;
        }
        let mesh = entries
            .get(&id)
            .filter(|entry| {
                entry.points.as_ptr() == Arc::as_ptr(&locus.points)
                    && entry.view == *view
                    && entry.origin == origin
                    && entry.color == color
                    && entry.width == width
                    && entry.pixels_per_point == pixels_per_point
                    && entry.options == options
            })
            .map(|entry| entry.mesh.clone())
            .unwrap_or_else(|| {
                let mesh = Arc::new(locus_mesh(
                    &locus.points,
                    place,
                    rect,
                    Stroke::new(width, color),
                    run,
                    (pixels_per_point, options),
                ));
                entries.insert(
                    id,
                    LocusDrawing {
                        points: Arc::downgrade(&locus.points),
                        view: *view,
                        origin,
                        color,
                        width,
                        pixels_per_point,
                        options,
                        mesh: mesh.clone(),
                    },
                );
                mesh
            });
        if !mesh.is_empty() {
            painter.add(Shape::Mesh(mesh));
        }
    }
}

/// Hands the paths of a locus to `draw`, each in `run`. A sample at most
/// half a pixel from the one before it is no corner of its path
/// (`GeneralPathClippedForCurvePlotter.drawTo`), nor is one between two
/// others beyond the same edge of `area`.
fn locus_runs(
    points: &[LocusPoint],
    place: impl Fn(f64, f64) -> Pos2,
    area: Rect,
    run: &mut Vec<Pos2>,
    mut draw: impl FnMut(&mut Vec<Pos2>),
) {
    // more than half of the widest line
    let area = area.expand(16.0);
    let beyond = |at: Pos2| {
        [
            at.x < area.min.x,
            at.x > area.max.x,
            at.y < area.min.y,
            at.y > area.max.y,
        ]
    };
    let mut flush = |run: &mut Vec<Pos2>| {
        if !run.is_empty() {
            draw(run);
            run.clear();
        }
    };
    run.clear();
    let mut last: Option<(Pos2, bool)> = None;
    for sample in geo_app_core::hit::canvas_locus_samples(points) {
        let at = place(sample.x, sample.y);
        if !at.is_finite() {
            flush(run);
            last = None;
            continue;
        }
        let near = |p: Pos2| (at.x - p.x).abs() <= 0.5 && (at.y - p.y).abs() <= 0.5;
        if last.is_some_and(|(p, line)| line == sample.line_to && near(p)) {
            continue;
        }
        last = Some((at, sample.line_to));
        if !sample.line_to {
            flush(run);
        }
        match run.as_mut_slice() {
            [.., one] if *one == at => {}
            [.., a, b] if (0..4).any(|i| [*a, *b, at].iter().all(|&p| beyond(p)[i])) => *b = at,
            _ => run.push(at),
        }
    }
    flush(run);
}

fn locus_mesh(
    points: &[LocusPoint],
    place: impl Fn(f64, f64) -> Pos2,
    area: Rect,
    stroke: Stroke,
    scratch: &mut Vec<Pos2>,
    (pixels_per_point, options): (f32, TessellationOptions),
) -> Mesh {
    let mut mesh = Mesh::default();
    let mut tess = Tessellator::new(pixels_per_point, options, [1, 1], Vec::new());
    let mut path = PathShape::line(Vec::new(), stroke);
    locus_runs(points, place, area, scratch, |run| match *run.as_slice() {
        // Epaint collapses a zero-length segment. Draw its round stroke
        // cap at the sample (CurvePlotterUtils.moveTo).
        [at] => tess.tessellate_circle(
            CircleShape::filled(at, stroke.width / 2.0, stroke.color),
            &mut mesh,
        ),
        _ => {
            std::mem::swap(&mut path.points, run);
            tess.tessellate_path(&path, &mut mesh);
            std::mem::swap(&mut path.points, run);
        }
    });
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Camera;
    use eframe::egui::Context;

    /// How many shapes a frame of `script` puts on the canvas.
    fn shapes(script: &str) -> usize {
        frame(&crate::workbench::Workbench::from_script(script).unwrap()).len()
    }

    /// The shapes a frame of `wb` puts on the canvas.
    fn frame(wb: &crate::workbench::Workbench) -> Vec<Shape> {
        let c = wb.construction();
        let t = Camera::STANDARD.transform(800.0, 600.0);
        let ctx = Context::default();
        ctx.set_fonts(theme::fonts());
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            let scene = Scene {
                visible: &|_| true,
                ghost: &|_| false,
                selected: None,
                also_selected: &[],
                hovered: None,
                palette: wb.palette(),
                cull: true,
                generation: wb.rebuilds(),
                label_offset: &|id| wb.label_offset(id),
                label_rects: None,
                text_rects: None,
                input_box_rects: None,
            };
            paint(ui.painter(), rect, c, &t, &scene);
        });
        out.textures_delta.clear();
        out.shapes.into_iter().map(|shape| shape.shape).collect()
    }

    /// The caller can request all objects (including the hidden
    /// ones). That does not recreate a removed drawing algorithm.
    #[test]
    fn applying_numeric_defaults_removes_the_chart_from_the_window() {
        let baseline = frame(&crate::workbench::Workbench::default()).len();
        for line in [
            "a = BarChart({1,2},{2,4},1)",
            "a = BoxPlot(1,1,{1,2,3,4,5})",
            "a = StepGraph({1,2,3},{1,3,2})",
        ] {
            let mut book = crate::workbench::Workbench::default();
            book.run_line(line).unwrap();
            assert!(frame(&book).len() > baseline, "{line}");
            book.apply_defaults(&["a".into()]).unwrap();
            assert_eq!(frame(&book).len(), baseline, "{line}");
            book.reload_current_ggb().unwrap();
            assert!(frame(&book).len() > baseline, "{line}");
        }
    }

    /// Every kind with a stroke draws the line type of its style.
    #[test]
    fn a_line_type_breaks_every_kind_of_stroke() {
        const SCENE: &str = "A = (1, 1)\nB = (3, 1)\nC = (2, 3)\n\
            k = Circle(A, B)\ne = Ellipse(A, B, C)\na = CircularArc(A, B, C)\n\
            s = CircularSector(A, B, C)\nf(x) = x^2\nv = Vector(A, B)\n\
            p = PolyLine(A, B, C)\n\
            q = Curve(cos(t), sin(t), t, 0, 5)\ni: x^3 + y^3 = 1\n\
            g = Polygon(A, B, C)\nD = Point(k)\nM = Midpoint(D, C)\nl = Locus(M, D)\n";
        for label in ["k", "e", "a", "s", "f", "v", "p", "q", "i", "g", "l"] {
            let count = |line_type: &str| {
                let mut wb = crate::workbench::Workbench::from_script(SCENE).unwrap();
                wb.edit_property(
                    &[label.to_owned()],
                    geo_app_core::properties::Field::LineType,
                    line_type,
                    None,
                )
                .unwrap();
                frame(&wb).len()
            };
            let (full, dashed) = (count("0"), count("1"));
            assert!(dashed > full + 5, "{label}: {full} {dashed}");
        }
    }

    #[test]
    fn list_angle_interval_selects_the_sector_drawn_after_reopening() {
        use crate::workbench::Workbench;
        use geo_app_core::properties::Field;
        let mut wb =
            Workbench::from_script("A = (3, 0)\nO = (0, 0)\nB = (1, 3)\nL = {Angle(A, O, B)}")
                .unwrap();
        let triangles = |wb: &Workbench| {
            frame(wb)
                .iter()
                .map(|shape| match shape {
                    Shape::Mesh(mesh) => mesh.indices.len() / 3,
                    _ => 0,
                })
                .sum::<usize>()
        };
        let small = triangles(&wb);
        wb.edit_property(&["L".into()], Field::AngleInterval, "2", None)
            .unwrap();
        let large = triangles(&wb);
        assert!(large > small, "{large} <= {small}");
        let mut reopened = Workbench::default();
        reopened
            .load_for_export(&wb.export_ggb(None).unwrap(), "sector")
            .unwrap();
        assert_eq!(triangles(&reopened), large);
        assert!(wb.undo());
        assert_eq!(triangles(&wb), small);
    }

    #[test]
    fn anonymous_angles_of_a_list_inherit_its_marks() {
        use geo_app_core::properties::Field;
        let mut wb = crate::workbench::Workbench::from_script(
            "A = (3, 0)\nO = (0, 0)\nB = (1, 3)\nL = {Angle(A, O, B)}",
        )
        .unwrap();
        let label = ["L".to_owned()];
        let undecorated = frame(&wb).len();
        wb.edit_property(&label, Field::AngleDecoration, "2", None)
            .unwrap();
        assert_eq!(frame(&wb).len(), undecorated + 2);
        wb.edit_property(&label, Field::LineType, "1", None)
            .unwrap();
        let dashed = frame(&wb).len();
        wb.edit_property(&label, Field::AngleDecoration, "3", None)
            .unwrap();
        assert!(frame(&wb).len() < dashed);

        let mut reopened = crate::workbench::Workbench::default();
        reopened
            .load_for_export(&wb.export_ggb(None).unwrap(), "list angle marks")
            .unwrap();
        let list = reopened.construction().id("L").unwrap();
        assert_eq!(reopened.property_value(list, Field::AngleDecoration), "3");
    }

    /// DrawSlider takes the foreground as a fallback for the track
    /// colour and applies the line opacity in either case.
    #[test]
    fn slider_tracks_use_the_imported_opacity_in_the_window() {
        let background = r#"<bgColor r="9" g="8" b="7" alpha="64"/>"#;
        let foreground = r#"<objColor r="28" g="28" b="31" alpha="0.1"/>"#;
        let line = r#"<lineStyle thickness="8" type="0" typeHidden="1" opacity="187"/>"#;
        let bg = Color32::from_rgb(9, 8, 7);
        let fg = Color32::from_rgb(28, 28, 31);
        for (track, color, stroke, rgb, alpha) in [
            (background, "", "", bg, 100),
            (background, foreground, "", bg, 64),
            (background, "", line, bg, 100),
            (background, foreground, line, bg, 187),
            ("", "", "", fg, 100),
            ("", foreground, "", fg, 100),
            ("", foreground, line, fg, 187),
        ] {
            let file = format!(
                r#"<geogebra format="5.0"><construction>
                <element type="numeric" label="n"><value val="1"/>
                <slider min="0" max="5" width="3" x="-4" y="-2" fixed="true" horizontal="true" showAlgebra="true"/>
                <show object="true" label="true"/>{track}{color}{stroke}</element></construction></geogebra>"#
            );
            let mut wb = crate::workbench::Workbench::default();
            wb.load_bytes(file.as_bytes(), "track").unwrap();
            let expected = rgb.gamma_multiply(alpha as f32 / 255.0);
            for again in [false, true] {
                if again {
                    wb.reload_current_ggb().unwrap();
                }
                assert!(
                    frame(&wb).iter().any(|s| matches!(s,
                        Shape::LineSegment { stroke, .. } if stroke.color == expected
                    )),
                    "{file} reload={again} expected {expected:?}"
                );
            }
        }
    }

    /// A list hands its point style to its points, a text stands for the
    /// caption that names it, and a vector has one of two heads.
    #[test]
    fn saved_styles_of_lists_captions_and_vectors_are_painted() {
        let load = |size: &str, head: &str| {
            let line_type = if head.is_empty() { 0 } else { 15 };
            let file = format!(
                r#"<geogebra format="5.0"><construction>
                <element type="point" label="A"><coords x="2" y="2" z="1"/><show object="true" label="true"/><dynamicCaption val="t"/></element>
                <element type="vector" label="v"><coords x="1" y="0" z="0"/><show object="true" label="true"/>{head}</element>
                <element type="numeric" label="n"><value val="1"/><slider min="0" max="5" width="3" x="-4" y="-2" fixed="true" horizontal="true" showAlgebra="true"/><show object="true" label="true"/><bgColor r="9" g="8" b="7" alpha="255"/></element>
                <expression label="t" exp="&quot;In place&quot;"/>
                <element type="text" label="t"><show object="false" label="false"/></element>
                <expression label="L" exp="{{(1, 1), (2, 1)}}"/>
                <element type="list" label="L"><show object="true" label="false"/><pointSize val="{size}"/><pointStyle val="10"/></element>
                <command name="Circle"><input a0="A" a1="2"/><output a0="c"/></command>
                <element type="conic" label="c"><show object="true" label="false"/></element>
                <command name="Translate"><input a0="{{c}}" a1="v"/><output a0="M"/></command>
                <element type="list" label="M"><show object="true" label="false"/><lineStyle thickness="3" type="{line_type}"/></element>
                </construction></geogebra>"#
            );
            let mut wb = crate::workbench::Workbench::default();
            wb.load_bytes(file.as_bytes(), "styles").unwrap();
            assert!(wb.construction().id("M").is_some());
            frame(&wb)
        };
        let dots = |shapes: &[Shape], radius: f32| {
            shapes
                .iter()
                .filter(|s| matches!(s, Shape::Circle(c) if c.radius == radius))
                .count()
        };
        let small = load("4", "");
        let large = load("9", r#"<headStyle val="1"/>"#);
        assert_eq!((dots(&small, 9.0), dots(&large, 9.0)), (0, 2));
        assert!(small
            .iter()
            .any(|s| matches!(s, Shape::Text(text) if text.galley.text() == "In place")));
        assert!(small
            .iter()
            .any(|s| matches!(s, Shape::LineSegment { stroke, .. }
            if stroke.color == Color32::from_rgb(9, 8, 7).gamma_multiply(100.0 / 255.0))));
        assert!(large.len() > small.len() + 5);
        let open = |shapes: &[Shape]| {
            shapes
                .iter()
                .any(|s| matches!(s, Shape::Path(p) if p.points.len() == 3 && !p.closed))
        };
        assert_eq!((open(&small), open(&large)), (false, true));
    }

    /// `DrawInputBox`: the caption is in the label font of the saved size and
    /// sits in the middle of the field, which starts right after it.
    #[test]
    fn the_caption_of_a_scaled_input_box_lines_up_with_its_field() {
        let load = |extra: &str| {
            let file = format!(
                r#"<geogebra format="5.0"><construction>
                <element type="numeric" label="a"><value val="7"/></element>
                <command name="InputBox"><input a0="a"/><output a0="field"/></command>
                <element type="textfield" label="field"><show object="true" label="true"/><caption val="Answer:"/><length val="10"/>{extra}</element>
                </construction></geogebra>"#
            );
            let mut wb = crate::workbench::Workbench::default();
            wb.load_bytes(file.as_bytes(), "field").unwrap();
            frame(&wb)
        };
        let parts = |shapes: &[Shape]| {
            let field = shapes.iter().find_map(|s| match s {
                Shape::Rect(r) if r.stroke.width == 1.0 => Some(r.rect),
                _ => None,
            });
            let caption = shapes.iter().find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == "Answer:" => Some((
                    Rect::from_min_size(t.pos, t.galley.size()),
                    t.galley.job.sections[0].format.font_id.size,
                )),
                _ => None,
            });
            (field.expect("a field"), caption.expect("a caption"))
        };
        let (plain_field, (plain_caption, plain_size)) = parts(&load(""));
        let (field, (caption, size)) = parts(&load(r#"<font serif="false" sizeM="2" style="0"/>"#));
        assert_eq!(size, 2.0 * plain_size);
        assert!((caption.center().y - field.center().y).abs() < 1.0);
        assert!((plain_caption.center().y - plain_field.center().y).abs() < 1.0);
        // the gap of `getLabelGap`, give or take the measure of the face
        let gap = field.left() - caption.right();
        let plain_gap = plain_field.left() - plain_caption.right();
        assert!((gap - plain_gap).abs() < 4.0, "{gap} {plain_gap}");
    }

    /// `DrawInputBox`: the saved background, font and alignment.
    #[test]
    fn an_input_box_draws_its_saved_background_font_and_alignment() {
        let load = |extra: &str| {
            let file = format!(
                r#"<geogebra format="5.0"><construction>
                <element type="numeric" label="a"><value val="7"/></element>
                <command name="InputBox"><input a0="a"/><output a0="field"/></command>
                <element type="textfield" label="field"><show object="true" label="false"/><length val="10"/>{extra}</element>
                </construction></geogebra>"#
            );
            let mut wb = crate::workbench::Workbench::default();
            wb.load_bytes(file.as_bytes(), "field").unwrap();
            frame(&wb)
        };
        let boxes = |shapes: &[Shape]| -> Vec<(Rect, Color32)> {
            shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect(r) if r.stroke.width == 1.0 => Some((r.rect, r.fill)),
                    _ => None,
                })
                .collect()
        };
        let texts = |shapes: &[Shape]| -> Vec<(Pos2, f32, bool)> {
            shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text(t) if t.galley.text() == "7" => {
                        let section = &t.galley.job.sections[0];
                        Some((t.pos, section.format.font_id.size, section.format.italics))
                    }
                    _ => None,
                })
                .collect()
        };
        let plain = load("");
        let styled = load(
            r#"<font serif="false" sizeM="2" style="3"/><textAlign val="right"/><bgColor r="255" g="200" b="0" alpha="255"/>"#,
        );
        let ([(small, white)], [(large, yellow)]) = (&boxes(&plain)[..], &boxes(&styled)[..])
        else {
            panic!("one field each: {:?} {:?}", boxes(&plain), boxes(&styled));
        };
        assert_eq!(*white, theme::WHITE);
        assert_eq!(*yellow, Color32::from_rgb(255, 200, 0));
        assert_eq!((small.width(), small.height()), (130.0, 30.0));
        assert_eq!((large.width(), large.height()), (259.0, 49.0));
        let [(at, size, italic)] = texts(&plain)[..] else {
            panic!("one text: {:?}", texts(&plain));
        };
        assert_eq!((size, italic), (label_font(), false));
        assert!(at.x < small.center().x);
        // bold is a second pass a fraction of a pixel to the right
        let [(first, size, italic), (second, ..)] = texts(&styled)[..] else {
            panic!("two passes: {:?}", texts(&styled));
        };
        assert_eq!((size, italic), (2.0 * label_font(), true));
        assert!(first.x > large.center().x && second.x > first.x);
    }

    /// The window's edits and the tags a snapshot kept draw as the file's.
    #[test]
    fn an_input_box_draws_the_look_the_window_set_and_a_snapshot_kept() {
        use geo_app_core::properties::Field;
        let file = |extra: &str| {
            format!(
                r#"<geogebra format="5.0"><construction>
                <element type="numeric" label="a"><value val="7"/></element>
                <command name="InputBox"><input a0="a"/><output a0="field"/></command>
                <element type="textfield" label="field"><show object="true" label="false"/><length val="10"/>{extra}</element>
                </construction></geogebra>"#
            )
        };
        let field = |shapes: &[Shape]| -> (Rect, Pos2) {
            let rect = shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Rect(r) if r.stroke.width == 1.0 => Some(r.rect),
                    _ => None,
                })
                .expect("a field");
            let text = shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text(t) if t.galley.text() == "7" => Some(t.pos),
                    _ => None,
                })
                .expect("a text");
            (rect, text)
        };
        let mut edited = crate::workbench::Workbench::default();
        edited.load_bytes(file("").as_bytes(), "field").unwrap();
        let labels = ["field".to_owned()];
        edited
            .edit_property(&labels, Field::TextSize, "200", None)
            .unwrap();
        edited
            .edit_property(&labels, Field::TextAlign, "2", None)
            .unwrap();
        let mut loaded = crate::workbench::Workbench::default();
        let tags = r#"<font serif="false" sizeM="2" style="0"/><textAlign val="right"/>"#;
        loaded.load_bytes(file(tags).as_bytes(), "field").unwrap();
        let mut kept = crate::workbench::Workbench::default();
        assert!(kept
            .restore_text(&loaded.snapshot_text())
            .unwrap()
            .is_empty());
        let mut reopened = crate::workbench::Workbench::default();
        assert!(reopened
            .restore_text(&edited.snapshot_text())
            .unwrap()
            .is_empty());
        let (large, at) = field(&frame(&loaded));
        assert_eq!((large.width(), large.height()), (259.0, 49.0));
        assert!(at.x > large.center().x);
        for wb in [&edited, &kept, &reopened] {
            assert_eq!(field(&frame(wb)), (large, at));
        }
    }

    #[test]
    fn charts_draw_by_layer_kind_and_construction_order() {
        let wb = crate::Workbench::from_script(
            "f(x) = x\ngraph = LineGraph({-3, 3}, {0, 0})\npie = PieChart({1, 2})\ndots = DotPlot({-1, 0, 1})\n$drawingStyle(_646f7473, 1, false, 3)",
        )
        .unwrap();
        let c = wb.construction();
        let ctx = Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let view = Camera::STANDARD.transform(800.0, 600.0);

        let meshes = |only: Option<&str>| {
            let visible = |id| only.is_none_or(|label| c.label(id) == label);
            let mut output = ctx.run_ui(Default::default(), |ui| {
                let scene = Scene {
                    visible: &visible,
                    ghost: &|_| false,
                    selected: None,
                    also_selected: &[],
                    hovered: None,
                    palette: wb.palette(),
                    cull: true,
                    generation: wb.rebuilds(),
                    label_offset: &|_| None,
                    label_rects: None,
                    text_rects: None,
                    input_box_rects: None,
                };
                paint(ui.painter(), rect, c, &view, &scene);
            });
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .filter_map(|shape| match shape.shape {
                    Shape::Mesh(mesh) => Some(mesh),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };

        let expected: Vec<_> = ["pie", "f", "graph", "dots"]
            .into_iter()
            .flat_map(|label| meshes(Some(label)))
            .collect();
        assert_eq!(expected.len(), 4);
        let actual = meshes(None);
        assert_eq!(actual.len(), expected.len());
        for (slot, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            assert!(actual == &expected, "wrong chart drawn in slot {slot}");
        }
    }

    #[test]
    fn a_lone_locus_point_draws_a_stroke_cap() {
        let at = Pos2::new(40.0, 50.0);
        let color = Color32::RED;
        let mesh = locus_mesh(
            &[LocusPoint {
                x: 40.0,
                y: 50.0,
                line_to: false,
            }],
            |x, y| Pos2::new(x as f32, y as f32),
            Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0)),
            Stroke::new(CURVE_WIDTH, color),
            &mut Vec::new(),
            (1.0, TessellationOptions::default()),
        );
        let mut bounds = Rect::NOTHING;
        for vertex in mesh.vertices.iter().filter(|v| v.color == color) {
            bounds.extend_with(vertex.pos);
        }
        assert!(bounds.is_positive() && bounds.contains(at), "{bounds:?}");
    }

    #[test]
    fn a_huge_circle_is_drawn_as_an_arc_not_skipped() {
        // Radius about 5e5 units = 2.5e7 px, far above the old 1e5 px cut-off,
        // and its rim passes through the middle of the picture.
        let base = shapes("A = (0, 0)\nB = (1, 0)\n");
        let with = shapes("A = (0, 0)\nB = (1, 0)\nC = (0, 1000000)\nk = Circle(A, B, C)\n");
        assert!(with > base + 1, "no arc was painted ({with} vs {base})");
    }

    #[test]
    fn an_angle_draws_a_sector_and_a_label() {
        let base = shapes("A = (1, 0)\nB = (0, 0)\nC = (1, 1)\n");
        let with = shapes("A = (1, 0)\nB = (0, 0)\nC = (1, 1)\nα = Angle(A, B, C)\n");
        assert!(with >= base + 3, "{with} vs {base}");
    }

    #[test]
    fn a_text_object_draws_its_value_on_the_canvas() {
        let base = shapes("A = (1, 0)");
        assert_eq!(shapes("A = (1, 0)\nt = \"Canvas text\""), base + 1);
    }

    #[test]
    fn a_thousand_texts_reuse_visible_layouts_through_pan_and_an_edit() {
        use crate::workbench::Workbench;
        use std::fmt::Write;

        let mut script = String::from("n = 1\n");
        for i in 0..1000 {
            let suffix = if i == 0 { " + n" } else { "" };
            let x = if i < 500 { 0 } else { 200 };
            writeln!(script, "t{i} = \"Canvas {i}\"{suffix}").unwrap();
            writeln!(
                script,
                "$textProperties(t{i}, -, -, -, -, -, world, {x}, 0)"
            )
            .unwrap();
        }
        let mut wb = Workbench::from_script(&script).unwrap();
        let ctx = Context::default();
        let text_rects = RefCell::new(Vec::new());
        let draw = |wb: &Workbench, camera: Camera| {
            let t = camera.transform(800.0, 600.0);
            let mut output = ctx.run_ui(Default::default(), |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
                let scene = Scene {
                    visible: &|id| wb.is_visible(id),
                    ghost: &|_| false,
                    selected: None,
                    also_selected: &[],
                    hovered: None,
                    palette: wb.palette(),
                    cull: true,
                    generation: wb.rebuilds(),
                    label_offset: &|_| None,
                    label_rects: None,
                    text_rects: Some(&text_rects),
                    input_box_rects: None,
                };
                paint(ui.painter(), rect, wb.construction(), &t, &scene);
            });
            output.textures_delta.clear();
            let painted = output
                .shapes
                .iter()
                .filter(|shape| matches!(shape.shape, Shape::Text(_)))
                .count();
            assert_eq!(text_rects.borrow().len(), painted);
            painted
        };
        let layouts = text::layouts_built();
        assert_eq!(draw(&wb, Camera::STANDARD), 500);
        assert_eq!(text::layouts_built() - layouts, 500);
        let pan = Camera {
            cx: 1.0,
            ..Camera::STANDARD
        };
        assert_eq!(draw(&wb, pan), 500);
        assert_eq!(text::layouts_built() - layouts, 500);
        assert!(wb.set_number(wb.construction().id("n").unwrap(), 2.0));
        assert_eq!(draw(&wb, pan), 500);
        assert_eq!(text::layouts_built() - layouts, 501);
    }

    #[test]
    fn imported_texts_keep_their_placement_on_pan_and_edits() {
        use crate::workbench::Workbench;

        fn text_shapes(wb: &Workbench, cam: Camera) -> HashMap<String, Pos2> {
            let ctx = Context::default();
            let t = cam.transform(800.0, 600.0);
            let mut output = ctx.run_ui(Default::default(), |ui| {
                let rect = Rect::from_min_size(Pos2::new(30.0, 40.0), vec2(800.0, 600.0));
                let scene = Scene {
                    visible: &|id| wb.is_visible(id),
                    ghost: &|_| false,
                    selected: None,
                    also_selected: &[],
                    hovered: None,
                    palette: wb.palette(),
                    cull: true,
                    generation: wb.rebuilds(),
                    label_offset: &|_| None,
                    label_rects: None,
                    text_rects: None,
                    input_box_rects: None,
                };
                paint(ui.painter(), rect, wb.construction(), &t, &scene);
            });
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .filter_map(|shape| {
                    let Shape::Text(text) = shape.shape else {
                        return None;
                    };
                    let row = text.galley.rows.first()?;
                    let baseline = row.pos.y + row.glyphs.first()?.pos.y;
                    let at = text.pos + vec2(0.0, baseline);
                    Some((text.galley.text().to_owned(), at))
                })
                .collect()
        }

        let mut wb = Workbench::default();
        let fixture = include_bytes!("../../../golden/ggb/saved/saved-texts-001.ggb");
        wb.load_bytes(fixture, "text.ggb").unwrap();
        let text = |wb: &Workbench, name| {
            let c = wb.construction();
            c.text(c.id(name).unwrap()).unwrap().to_owned()
        };
        let caption = text(&wb, "caption");
        let note = text(&wb, "note");
        let marker = text(&wb, "marker");
        let hidden = text(&wb, "hiddenText");
        let readout = text(&wb, "readout");
        let first = text_shapes(&wb, Camera::STANDARD);
        let pan = text_shapes(
            &wb,
            Camera {
                cx: 1.0,
                ..Camera::STANDARD
            },
        );
        assert_eq!(first[&caption], Pos2::new(81.0, 113.0));
        assert_eq!(first[&caption], pan[&caption]);
        assert_eq!(first[&note], Pos2::new(280.0, 240.0));
        assert_eq!(first[&note] - pan[&note], vec2(50.0, 0.0));
        assert_eq!(first[&marker] - pan[&marker], vec2(50.0, 0.0));
        assert!(!first.contains_key(&hidden));
        assert!(first.contains_key(&readout));

        let p = wb.construction().id("P").unwrap();
        let a = wb.construction().id("a").unwrap();
        assert!(wb.move_point(p, 2.0, 1.0));
        assert!(wb.set_number(a, 8.5));
        let after = text_shapes(&wb, Camera::STANDARD);
        assert_eq!(after[&marker], Pos2::new(530.0, 290.0));
        assert_eq!(after[&caption], first[&caption]);
        assert_eq!(after[&note], first[&note]);
        assert!(!after.contains_key(&readout));
        assert!(after.contains_key(&text(&wb, "readout")));
    }

    #[test]
    fn the_canvas_draws_both_branches_of_a_fractional_power() {
        let w = crate::workbench::Workbench::from_script("f(x)=x^(2/3)\nM={f}").unwrap();
        let shapes = frame(&w);
        let graph_points = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Mesh(mesh) => Some(mesh.vertices.iter().map(|vertex| vertex.pos)),
                _ => None,
            })
            .flatten()
            .collect::<Vec<_>>();
        assert!(graph_points.iter().any(|point| point.x < 350.0));
        assert!(graph_points.iter().any(|point| point.x > 450.0));
    }

    #[test]
    fn the_canvas_keeps_a_displaced_points_label_offset_when_a_root_returns() {
        let mut w = crate::workbench::Workbench::from_script(
            "f(x)=sin(x)\nh(x)=0\nb=10\nR=Intersect(f,h,1,b)\nd=x(R_{3})",
        )
        .unwrap();
        let b = w.construction().id("b").unwrap();
        assert!(w.set_number(b, 2.0));
        w.run_line("R=(1,3)").unwrap();
        let id = w.construction().id("R").unwrap();
        let label_at = |w: &crate::workbench::Workbench, label| {
            frame(w)
                .into_iter()
                .find_map(|shape| {
                    let Shape::Text(text) = shape else {
                        return None;
                    };
                    (text.galley.text() == label).then_some(text.pos)
                })
                .unwrap_or_else(|| panic!("no label drawn for {label}"))
        };
        let before = label_at(&w, "R");
        w.set_label_offset(id, (40.0, 30.0));
        assert_eq!(label_at(&w, "R") - before, vec2(40.0, 30.0));
        assert!(w.set_number(b, 10.0));
        assert_eq!(label_at(&w, "R_{1}") - before, vec2(40.0, 30.0));
    }

    #[test]
    fn a_function_draws_its_graph_and_label() {
        let base = shapes("A = (5, 5)\n");
        assert_eq!(shapes("A = (5, 5)\nf(x) = x^2\n"), base + 2);
    }

    #[test]
    fn a_conic_draws_its_curve_and_label() {
        let base = shapes("A = (0, 0)\nB = (2, 0)\nC = (1, 2)\n");
        let with = shapes("A = (0, 0)\nB = (2, 0)\nC = (1, 2)\ne = Ellipse(A, B, C)\n");
        assert_eq!(with, base + 2);
    }

    /// A frame painted after the hovered or selected object was deleted
    /// skips it instead of reading the value of an id the construction no
    /// longer has (`Construction::value` panics for one).
    #[test]
    fn a_stale_hovered_or_selected_id_is_not_painted() {
        let mut wb = crate::workbench::Workbench::from_script(
            "A = (0, 0)\nB = (2, 1)\nf = Line(A, B)\ng: x^2 + y^2 = 4\n",
        )
        .unwrap();
        let c = wb.construction();
        let f = c.id("f").unwrap();
        let g = c.id("g").unwrap();
        let t = Camera::STANDARD.transform(800.0, 600.0);
        // deleting the clicked line leaves its id with the objects that
        // follow it renumbered, or out of range
        assert!(wb.delete(f));
        let stale = [f, g];
        let ctx = Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            for (hovered, selected) in [(stale[0], stale[1]), (stale[1], stale[0])] {
                let scene = Scene {
                    visible: &|_| true,
                    ghost: &|_| false,
                    selected: Some(selected),
                    also_selected: &[],
                    hovered: Some(hovered),
                    palette: wb.palette(),
                    cull: true,
                    generation: wb.rebuilds(),
                    label_offset: &|_| None,
                    label_rects: None,
                    text_rects: None,
                    input_box_rects: None,
                };
                paint(ui.painter(), rect, wb.construction(), &t, &scene);
            }
        });
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty());
    }
}
