//! Draws a construction as an SVG image.

use crate::algo::conic_nd::ConicType;
use crate::algo::vector;
use crate::kernel::control::formula_field;
use crate::kernel::text::TextPosition;
use crate::kernel::{Construction, Id, Kind, Value};
use std::collections::HashMap;
use std::fmt::Write;

mod extras;

/// The colour the drawing gives a text object (the app palette's curve
/// colour, which the canvas paints texts with); point labels keep the
/// group's own.
const TEXT_COLOR: geo_latex::Color = [0x1c, 0x1c, 0x1f];

fn hex([r, g, b]: geo_latex::Color) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The rectangle of the plane that is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub xmin: f64,
    pub ymin: f64,
    pub xmax: f64,
    pub ymax: f64,
}

fn vector_start(c: &Construction, id: Id) -> Option<(f64, f64)> {
    c.vector_anchor(id).unwrap_or_else(|| vector::start(c, id))
}

impl View {
    /// A view fitted to points and bounded shapes, with a margin. A text
    /// does not take part: one parked at a huge coordinate would swallow
    /// the drawing; only a construction of texts alone is fitted to them.
    pub fn fit(c: &Construction) -> View {
        Self::fit_visible(c, |_| true)
    }

    /// Fit the same visible objects that the caller will render.
    pub fn fit_visible(c: &Construction, visible: impl Fn(crate::Id) -> bool) -> View {
        let empty = || View {
            xmin: f64::INFINITY,
            ymin: f64::INFINITY,
            xmax: f64::NEG_INFINITY,
            ymax: f64::NEG_INFINITY,
        };
        let mut v = empty();
        let mut list_items_left = crate::expr::MAX_PASS_CANVAS_LIST_ITEMS;
        let mut texts = empty();
        let mut grow = |x: f64, y: f64| {
            if !(x.is_finite() && y.is_finite()) {
                return;
            }
            v.xmin = v.xmin.min(x);
            v.ymin = v.ymin.min(y);
            v.xmax = v.xmax.max(x);
            v.ymax = v.ymax.max(y);
        };
        let mut grow_text = |x: f64, y: f64| {
            texts.xmin = texts.xmin.min(x);
            texts.ymin = texts.ymin.min(y);
            texts.xmax = texts.xmax.max(x);
            texts.ymax = texts.ymax.max(y);
        };
        for id in c.ids().filter(|&id| {
            !c.label(id).starts_with('\0') && !c.number_off_drawing(id) && visible(id)
        }) {
            if let Some([xmin, ymin, xmax, ymax]) = c.chart(id).and_then(|chart| chart.bounds()) {
                grow(xmin, ymin);
                grow(xmax, ymax);
                continue;
            }
            if c.image(id)
                .is_some_and(|image| !image.placement.is_screen())
            {
                if let Some(quad) = c.image_quad(id, 50.0) {
                    for [x, y] in quad {
                        grow(x, y);
                    }
                }
            }
            match c.value(id) {
                Value::Point { x, y } => {
                    grow(x, y);
                    if let Some(turtle) = c.turtle(id) {
                        let pose = turtle.walk(
                            |x, y| (x, y),
                            |from, to, _| {
                                grow(from.0, from.1);
                                grow(to.0, to.1);
                            },
                        );
                        if let Some(pose) = pose {
                            grow(pose.at.0, pose.at.1);
                        }
                    }
                }
                Value::Segment { x1, y1, x2, y2 } => {
                    grow(x1, y1);
                    grow(x2, y2);
                }
                Value::Circle { cx, cy, r } => {
                    grow(cx - r, cy - r);
                    grow(cx + r, cy + r);
                }
                Value::Conic {
                    ty: ConicType::SinglePoint | ConicType::Circle | ConicType::Ellipse,
                } => {
                    if let Some(conic) = c.conic(id) {
                        let [x, y] = conic.midpoint;
                        if conic.ty == ConicType::SinglePoint {
                            grow(x, y);
                            continue;
                        }
                        let [a, b] = conic.half_axes;
                        let [[ux, uy], [vx, vy]] = conic.eigenvec;
                        let dx = (a * ux).hypot(b * vx);
                        let dy = (a * uy).hypot(b * vy);
                        let [xmin, ymin, xmax, ymax] = [x - dx, y - dy, x + dx, y + dy];
                        if [xmin, ymin, xmax, ymax].into_iter().all(f64::is_finite) {
                            grow(xmin, ymin);
                            grow(xmax, ymax);
                        }
                    }
                }
                Value::Ray { x, y, .. } => grow(x, y),
                Value::PenStroke { .. } => {
                    if let Some([xmin, xmax, ymin, ymax]) = c.stroke(id).and_then(|s| s.bounds()) {
                        grow(xmin, ymin);
                        grow(xmax, ymax);
                    }
                }
                Value::Polygon { .. } | Value::PolyLine { .. } => {
                    for (x, y) in c.vertices(id).flatten() {
                        grow(x, y);
                    }
                }
                Value::List { .. } if list_items_left > 0 => {
                    if let Some(list) = c.elements(id) {
                        list.canvas_members(c, &mut list_items_left, |member| {
                            if let Some(ends) = member.bounds(c) {
                                for (x, y) in ends {
                                    grow(x, y);
                                }
                            }
                            std::ops::ControlFlow::Continue(())
                        });
                    }
                }
                Value::Vector { x, y } => {
                    if let Some((x0, y0)) = vector_start(c, id) {
                        grow(x0, y0);
                        grow(x0 + x, y0 + y);
                    }
                }
                Value::Arc { .. } | Value::Sector { .. } => {
                    if let Some(a) = c.arc(id) {
                        for (x, y) in arc_path(&a) {
                            grow(x, y);
                        }
                    }
                }
                Value::Text => {
                    if let Some(TextPosition::World { x, y }) = c.text_position(id) {
                        if x.is_finite() && y.is_finite() {
                            grow_text(x, y);
                        }
                    }
                }
                _ => {}
            }
        }
        let v = if v.xmin.is_finite() { v } else { texts };
        if !v.xmin.is_finite() {
            return View {
                xmin: -5.0,
                ymin: -5.0,
                xmax: 5.0,
                ymax: 5.0,
            };
        }
        let pad = (0.08 * (v.xmax - v.xmin).max(v.ymax - v.ymin)).max(0.5);
        View {
            xmin: v.xmin - pad,
            ymin: v.ymin - pad,
            xmax: v.xmax + pad,
            ymax: v.ymax + pad,
        }
    }

    /// The smallest view containing both.
    pub fn union(self, o: View) -> View {
        View {
            xmin: self.xmin.min(o.xmin),
            ymin: self.ymin.min(o.ymin),
            xmax: self.xmax.max(o.xmax),
            ymax: self.ymax.max(o.ymax),
        }
    }
}

/// Renders the construction into an SVG document of the given pixel size.
pub fn render(c: &Construction, view: View, width: u32, height: u32) -> String {
    render_visible(c, view, width, height, |_| true)
}

/// Renders the objects selected by a caller's visibility state.
pub fn render_visible(
    c: &Construction,
    view: View,
    width: u32,
    height: u32,
    visible: impl Fn(crate::Id) -> bool,
) -> String {
    render_visible_with_label_offsets(c, view, width, height, visible, |_| None)
}

/// Renders visible objects using the caller's saved label positions.
pub fn render_visible_with_label_offsets(
    c: &Construction,
    view: View,
    width: u32,
    height: u32,
    visible: impl Fn(Id) -> bool,
    label_offset: impl Fn(Id) -> Option<(f64, f64)>,
) -> String {
    let (w, h) = (width as f64, height as f64);
    let (vw, vh) = (view.xmax - view.xmin, view.ymax - view.ymin);
    let scale = (w / vw).min(h / vh);
    // Centre the view inside the image.
    let ox = 0.5 * (w - vw * scale);
    let oy = 0.5 * (h - vh * scale);
    let sx = |x: f64| ox + (x - view.xmin) * scale;
    let sy = |y: f64| h - oy - (y - view.ymin) * scale;

    let screen = |(x, y)| (sx(x), sy(y));
    let mut out = String::new();
    let mut definitions = String::new();
    let mut assets = HashMap::new();
    let mut ids: Vec<_> = c
        .ids()
        .filter(|&id| !c.label(id).starts_with('\0') && !c.number_off_drawing(id) && visible(id))
        .collect();
    for &id in &ids {
        if let Some(source) = c.construction_source(id) {
            let _ = writeln!(definitions, "{} = {}", escape(c.label(id)), escape(source));
        }
    }
    let _ = writeln!(
        out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"##,
    );
    if !definitions.is_empty() {
        let _ = writeln!(out, "<desc>{}</desc>", definitions.trim_end());
    }
    let _ = writeln!(
        out,
        r##"<rect width="100%" height="100%" fill="#ffffff"/>"##
    );
    if c.images().len() != 0 {
        out.push_str("<defs>\n");
        for &id in &ids {
            if let Some(image) = c.image(id).filter(|image| !image.name.is_empty()) {
                let index = assets.len();
                assets.entry(image.asset.id()).or_insert_with(|| {
                    extras::image_source(&mut out, index, &image.asset);
                    index
                });
            }
        }
        out.push_str("</defs>\n");
    }
    ids.sort_by_key(|&id| c.drawing_order(id));
    for &id in &ids {
        if let Some(image) = c
            .image(id)
            .filter(|image| image.style.background && !image.name.is_empty())
        {
            extras::image(&mut out, c, id, assets[&image.asset.id()], scale, screen);
        }
    }
    let mut list_items_left = crate::expr::MAX_PASS_CANVAS_LIST_ITEMS;
    for layer in c.drawing_layers() {
        let same_layer = |id| c.drawing_style(id).layer == layer;
        for &id in ids.iter().filter(|&&id| same_layer(id)) {
            if let Some(image) = c
                .image(id)
                .filter(|image| !image.style.background && !image.name.is_empty())
            {
                extras::image(&mut out, c, id, assets[&image.asset.id()], scale, screen);
            } else if c.kind(id) != Kind::Function && c.chart(id).is_some() {
                extras::chart(&mut out, c, id, scale, screen);
            }
        }
        render_geometry(
            &mut out,
            c,
            view,
            (w, h),
            ids.iter().copied().filter(|&id| same_layer(id)),
            &label_offset,
            &mut list_items_left,
        );
    }
    out.push_str("</svg>\n");
    out
}

fn render_geometry(
    out: &mut String,
    c: &Construction,
    view: View,
    (w, h): (f64, f64),
    ids: impl Iterator<Item = Id>,
    label_offset: &impl Fn(Id) -> Option<(f64, f64)>,
    list_items_left: &mut usize,
) {
    let frame = crate::plot::Frame::fit(view, w, h);
    let scale = frame.scale();
    let ox = 0.5 * (w - (view.xmax - view.xmin) * scale);
    let oy = 0.5 * (h - (view.ymax - view.ymin) * scale);
    let sx = |x: f64| ox + (x - view.xmin) * scale;
    let sy = |y: f64| h - oy - (y - view.ymin) * scale;
    let widget_position = |id| match c.widget_anchor(id) {
        Some((true, point)) => Some(point),
        Some((false, (x, y))) => {
            let pixel = |v: f64| f64::from((v + 0.5).floor() as i32);
            Some((pixel(sx(x)), pixel(sy(y))))
        }
        None => label_offset(id),
    };
    let (vw, vh) = (view.xmax - view.xmin, view.ymax - view.ymin);
    let mut lines = String::new();
    let mut polygons = String::new();
    let mut angles = String::new();
    let mut segments = String::new();
    let mut circles = String::new();
    let mut points = String::new();
    let mut texts = String::new();
    let mut controls = String::new();

    // Used to draw an "infinite" line as a segment longer than the view.
    let (mx, my) = (0.5 * (view.xmin + view.xmax), 0.5 * (view.ymin + view.ymax));
    let reach = vw.hypot(vh);
    let write_line = |out: &mut String, [(x1, y1), (x2, y2)]: [(f64, f64); 2]| {
        let pixels = [sx(x1), sy(y1), sx(x2), sy(y2)];
        if pixels.iter().all(|v| v.is_finite()) {
            let [x1, y1, x2, y2] = pixels;
            let _ = writeln!(
                out,
                r#"<line x1="{x1:.2}" y1="{y1:.2}" x2="{x2:.2}" y2="{y2:.2}"/>"#
            );
        }
    };
    let write_circle = |out: &mut String, cx, cy, r: f64| {
        let _ = writeln!(
            out,
            r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}"/>"#,
            sx(cx),
            sy(cy),
            r * scale,
        );
    };
    let write_conic = |out: &mut String, d: &crate::ConicData| {
        let drawn = crate::plot::conic::plot(d, &frame);
        if drawn.cubics.is_empty() {
            write_paths(out, &drawn.paths);
        }
        for path in &drawn.cubics {
            let (x, y) = path.segments[0][0];
            let _ = write!(out, r#"<path fill="none" d="M {x:.2},{y:.2}"#);
            for &[_, (x1, y1), (x2, y2), (x, y)] in &path.segments {
                let _ = write!(out, " C {x1:.2},{y1:.2} {x2:.2},{y2:.2} {x:.2},{y:.2}");
            }
            if path.closed {
                out.push_str(" Z");
            }
            let _ = writeln!(out, r#""/>"#);
        }
        for (point, radius) in [(drawn.point, 4), (drawn.dot, 1)] {
            if let Some((px, py)) = point {
                let _ = write!(
                    out,
                    r##"<circle cx="{px:.2}" cy="{py:.2}" r="{radius}" fill="#202124" stroke="none"/>"##,
                );
            }
        }
    };
    for id in ids {
        if c.chart(id).is_some() {
            if c.kind(id) == Kind::Function {
                extras::chart(&mut segments, c, id, scale, |(x, y)| (sx(x), sy(y)));
            }
            continue;
        }
        if c.kind(id) == Kind::Number && c.is_function_area(id) {
            let window = [view.xmin, view.xmax];
            let appearance = c.appearance(id);
            let opacity = appearance
                .fill_opacity
                .or_else(|| appearance.saved_fill.as_ref()?.opacity)
                .unwrap_or(0.1);
            let stroke = if c.drawing_style(id).line_thickness > 0 {
                "#202124"
            } else {
                "none"
            };
            let width = f64::from(c.drawing_style(id).line_thickness) / 2.0;
            let mut contour = |world: &[(f64, f64)]| {
                let _ = write!(
                    polygons,
                    r##"<polygon fill="#202124" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="{width}" points=""##
                );
                for &(x, y) in world {
                    let (x, y) = (sx(x).clamp(-10.0, w + 10.0), sy(y).clamp(-10.0, h + 10.0));
                    let _ = write!(polygons, "{x:.2},{y:.2} ");
                }
                polygons.push_str("\"/>\n");
            };
            if c.sum_area(id).is_some() {
                crate::plot::area::sum(c, id, window, |world| contour(&world));
            } else if let Some(world) = crate::plot::area::integral(c, id, &frame) {
                contour(&world);
            }
            continue;
        }
        match c.value(id) {
            v @ Value::Line { .. } => {
                let Some((a, b, k)) = v.unit_line() else {
                    continue;
                };
                let d = a * mx + b * my + k;
                let (fx, fy) = (mx - a * d, my - b * d);
                write_line(
                    &mut lines,
                    [
                        (fx - reach * b, fy + reach * a),
                        (fx + reach * b, fy - reach * a),
                    ],
                );
            }
            Value::Segment { x1, y1, x2, y2 } => write_line(&mut segments, [(x1, y1), (x2, y2)]),
            Value::Circle { cx, cy, r } if r.is_finite() => write_circle(&mut circles, cx, cy, r),
            Value::Point { .. } if c.turtle(id).is_some() => {
                if let Some(turtle) = c.turtle(id) {
                    let bounds = [0.0, 0.0, w, h];
                    write_turtle(turtle, &mut points, bounds, |x, y| (sx(x), sy(y)));
                }
            }
            Value::Point { x, y } if x.is_finite() && y.is_finite() => {
                let free = c.def(id).is_free();
                let (fill, radius) = if free {
                    ("#1a73e8", 5.0)
                } else {
                    ("#5f6368", 4.0)
                };
                let _ = writeln!(
                    points,
                    r##"<circle cx="{px:.2}" cy="{py:.2}" r="{radius}" fill="{fill}" stroke="#ffffff" stroke-width="1"/>"##,
                    px = sx(x),
                    py = sy(y),
                );
                if c.drawing_style(id).show_label {
                    let _ = writeln!(
                        points,
                        r#"<text x="{:.2}" y="{:.2}">{}</text>"#,
                        sx(x) + 8.0,
                        sy(y) - 8.0,
                        escape(c.label(id)),
                    );
                } else {
                    points.push('\n');
                }
            }
            Value::Ray { x, y, a, b, .. } => {
                // A half-line from the start point along (b, -a), long
                // enough to leave the view.
                let far = (reach + (x - mx).hypot(y - my)) / a.hypot(b);
                let _ = writeln!(
                    lines,
                    r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}"/>"##,
                    sx(x),
                    sy(y),
                    sx(x + far * b),
                    sy(y - far * a),
                );
            }
            Value::Vector { x: vx, y: vy } if vx.is_finite() && vy.is_finite() => {
                let Some((x0, y0)) = vector_start(c, id) else {
                    continue;
                };
                let (px, py) = (sx(x0), sy(y0));
                let (qx, qy) = (sx(x0 + vx), sy(y0 + vy));
                if ![px, py, qx, qy].into_iter().all(f64::is_finite) {
                    continue;
                }
                let open = c.appearance(id).vector_arrow.unwrap_or(false);
                let thickness = f64::from(c.drawing_style(id).line_thickness);
                let width = thickness * 0.5;
                // As on the canvas, a zero vector still has a shaft at
                // its anchor, but no direction from which to build a head.
                let head = crate::algo::vector::vector_head((px, py), (qx, qy), thickness, open);
                let (end_x, end_y) = match head {
                    Some([(lx, ly), _, (rx, ry)]) if !open => (lx.midpoint(rx), ly.midpoint(ry)),
                    _ => (qx, qy),
                };
                let _ = writeln!(
                    segments,
                    r#"<line x1="{px:.2}" y1="{py:.2}" x2="{end_x:.2}" y2="{end_y:.2}" stroke-width="{width:.2}"/>"#,
                );
                let Some([(lx, ly), _, (rx, ry)]) = head else {
                    continue;
                };
                if open {
                    let _ = writeln!(
                        segments,
                        r#"<polyline points="{lx:.2},{ly:.2} {qx:.2},{qy:.2} {rx:.2},{ry:.2}" fill="none" stroke-width="{width:.2}"/>"#,
                    );
                } else {
                    let _ = writeln!(
                        segments,
                        r##"<polygon points="{qx:.2},{qy:.2} {lx:.2},{ly:.2} {rx:.2},{ry:.2}" stroke="none" fill="#202124"/>"##,
                    );
                }
            }
            Value::Polygon { .. } => {
                let mut pts = String::new();
                for (x, y) in c.vertices(id).flatten() {
                    let _ = write!(pts, "{:.2},{:.2} ", sx(x), sy(y));
                }
                let _ = writeln!(polygons, r##"<polygon points="{}"/>"##, pts.trim_end());
            }
            Value::PolyLine { .. } => {
                // An undefined point leaves a hole, as in GeoGebra's drawing.
                let mut pts = String::new();
                for v in c.vertices(id).chain([None]) {
                    match v {
                        Some((x, y)) => {
                            let _ = write!(pts, "{:.2},{:.2} ", sx(x), sy(y));
                        }
                        None if !pts.is_empty() => {
                            let _ = writeln!(
                                segments,
                                r##"<polyline points="{}" fill="none"/>"##,
                                pts.trim_end()
                            );
                            pts.clear();
                        }
                        None => {}
                    }
                }
            }
            Value::Conic { .. } => {
                let Some(d) = c.conic(id) else {
                    continue;
                };
                write_conic(&mut segments, &d);
            }
            Value::ImplicitCurve => {
                write_paths(&mut segments, &crate::plot::implicit::traced(c, id, &frame));
            }
            // `DrawInequality`: a Boolean function of one variable is a
            // region, drawn only when its borders are polynomials.
            Value::Function if c.is_boolean_function(id) => {
                if c.line_inequality(id).is_some() {
                    write_inequality(&mut polygons, &mut segments, c, id, &frame);
                }
            }
            Value::Function => {
                let drawn = crate::plot::function::object(c, id, &frame, 0.0);
                write_paths(&mut segments, &drawn.paths);
            }
            Value::Arc { .. } | Value::Sector { .. } => {
                let Some(a) = c.arc(id) else {
                    continue;
                };
                let mut pts = String::new();
                for (x, y) in arc_path(&a) {
                    let _ = write!(pts, "{:.2},{:.2} ", sx(x), sy(y));
                }
                let pts = pts.trim_end();
                if a.sector {
                    let _ = writeln!(polygons, r##"<polygon points="{pts}"/>"##);
                }
                let _ = writeln!(segments, r##"<polyline points="{pts}" fill="none"/>"##);
            }
            // a free angle with an interval is drawn as a slider below
            Value::Number(_)
                if c.kind(id) == Kind::Angle
                    && !(matches!(c.def(id), crate::Def::Angle(_))
                        && c.slider_interval(id).is_some()) =>
            {
                let Some(g) = c.angle_geometry(id) else {
                    continue;
                };
                write_angle(&mut angles, g, scale, |x, y| (sx(x), sy(y)));
            }
            Value::Locus { .. } => {
                let Some(locus) = c.locus(id) else {
                    continue;
                };
                write_locus(&locus.points, &mut segments, |x, y| (sx(x), sy(y)));
            }
            Value::PenStroke { .. } => {
                if let Some(stroke) = c.stroke(id) {
                    write_stroke(stroke, &mut segments, |x, y| (sx(x), sy(y)));
                }
            }
            Value::Number(value) if matches!(c.kind(id), Kind::Number | Kind::Angle) => {
                if let Some(slider) = c.slider_geometry(id, (scale, scale), |(x, y)| (sx(x), sy(y)))
                {
                    let (x1, y1) = slider.start;
                    let (x2, y2) = slider.end;
                    let (cx, cy) = slider.knob;
                    let r = slider.radius;
                    let _ = writeln!(
                        controls,
                        r##"<line x1="{x1:.2}" y1="{y1:.2}" x2="{x2:.2}" y2="{y2:.2}" stroke="#8493a3" stroke-width="5" stroke-linecap="round"/><circle cx="{cx:.2}" cy="{cy:.2}" r="{r:.2}" fill="#1a73e8" stroke="#1c1c1f"/>"##,
                    );
                    if c.drawing_style(id).show_label {
                        let (x, y) = slider.label_anchor();
                        let (dx, dy) = label_offset(id).unwrap_or_default();
                        let (x, y) = (x + dx, y + dy);
                        let _ = writeln!(
                            controls,
                            r#"<text x="{x:.2}" y="{y:.2}">{}</text>"#,
                            escape(&c.slider_label(id, value))
                        );
                    }
                }
            }
            Value::Bool(value) => {
                use crate::kernel::control::{CHECKBOX_INSET, CHECKBOX_SIZE};
                if let Some((x, y)) = c.checkbox_position(id) {
                    let (x, y) = (x + CHECKBOX_INSET, y + CHECKBOX_INSET);
                    let size = CHECKBOX_SIZE;
                    let fill = if value { "#1a73e8" } else { "#ffffff" };
                    let _ = writeln!(
                        controls,
                        r##"<rect x="{x:.2}" y="{y:.2}" width="{size:.2}" height="{size:.2}" fill="{fill}" stroke="#5f6368"/>"##
                    );
                    if value {
                        let _ = writeln!(
                            controls,
                            r##"<path d="M {:.2} {:.2} l 5 5 10 -10" fill="none" stroke="#ffffff" stroke-width="2"/>"##,
                            x + 6.0,
                            y + 13.0,
                        );
                    }
                    if c.drawing_style(id).show_label {
                        let caption = c.checkbox_caption(id);
                        let (x, y) = (x + size + 9.0, y + size / 2.0);
                        if let Some(source) = crate::kernel::control::latex_caption(&caption) {
                            let formula = geo_latex::layout(
                                source,
                                16.0,
                                geo_latex::Style::Display,
                                geo_latex::Face::default(),
                            );
                            geo_latex::write_svg(
                                &mut controls,
                                &formula,
                                x - 4.0,
                                y - f64::from(formula.size()[1]) / 2.0,
                                TEXT_COLOR,
                            );
                        } else {
                            let _ = writeln!(
                                controls,
                                r#"<text x="{x:.2}" y="{:.2}">{}</text>"#,
                                y + 5.0,
                                escape(&caption),
                            );
                        }
                    }
                }
            }
            Value::Curve { .. } => {
                for path in crate::plot::cartesian(c, id, &frame) {
                    let mut points = String::new();
                    for (x, y) in path {
                        let _ = write!(points, "{x:.2},{y:.2} ");
                    }
                    let _ = writeln!(
                        segments,
                        r#"<polyline points="{}" fill="none"/>"#,
                        points.trim_end()
                    );
                }
            }
            Value::FunctionNVar if c.is_plane_inequality(id) => {
                write_inequality(&mut polygons, &mut segments, c, id, &frame);
            }
            Value::List { .. } => {
                use std::ops::ControlFlow;
                if let Some(list) = c.elements(id) {
                    list.canvas_members(c, list_items_left, |member| {
                        if member.object.is_some() {
                            return ControlFlow::Continue(());
                        }
                        match member.value {
                            Value::Number(_) => {
                                if let Some(angle) = member.angle(c) {
                                    write_angle(&mut angles, angle, scale, |x, y| (sx(x), sy(y)));
                                }
                            }
                            Value::Point { x, y } if x.is_finite() && y.is_finite() => {
                                let (x, y) = (sx(x), sy(y));
                                let _ =
                                    writeln!(points, r#"<circle cx="{x:.2}" cy="{y:.2}" r="4"/>"#);
                            }
                            Value::Circle { cx, cy, r }
                                if [cx, cy, r].into_iter().all(f64::is_finite) =>
                            {
                                write_circle(&mut circles, cx, cy, r);
                            }
                            Value::Conic { .. } => {
                                if let Some(d) = member.conic(c) {
                                    write_conic(&mut segments, &d);
                                }
                            }
                            Value::Function | Value::Curve { .. } => {
                                write_paths(&mut segments, &member.curve_paths(c, &frame));
                            }
                            _ => {
                                if let Some(ends) = member.straight_endpoints(frame.visible(0.0)) {
                                    write_line(&mut segments, ends);
                                }
                            }
                        }
                        ControlFlow::Continue(())
                    });
                }
            }
            Value::InputBox => {
                let [x, y, width, height] = c.input_box_rect(id);
                let box_position = c.input_box_style(id).position.map(f64::from);
                let (label_x, y) = widget_position(id).unwrap_or((box_position[0], y));
                let x = label_x + (x - box_position[0]);
                let baseline = y + 20.0;
                let [x, y, width, height] = if c.symbolic_mode(id) {
                    let (style, face) = (geo_latex::Style::Display, geo_latex::Face::default());
                    let formula = geo_latex::layout(&c.input_box_latex(id), 16.0, style, face);
                    let tall = f64::from(formula.size()[1].ceil()) + 2.0;
                    formula_field([x, y, width, height], tall, 1.0, h)
                } else {
                    [x, y, width, height]
                };
                let caption = escape(c.input_box_caption(id));
                let text = escape(&c.input_box_text(id));
                let text_y = height / 2.0 + 5.0;
                let _ = writeln!(
                    controls,
                    r##"<rect x="{x:.2}" y="{y:.2}" width="{width:.2}" height="{height:.2}" fill="#ffffff" stroke="#777777"/>"##,
                );
                let _ = writeln!(
                    controls,
                    r#"<svg x="{x:.2}" y="{y:.2}" width="{width:.2}" height="{height:.2}" overflow="hidden"><text x="6" y="{text_y}">{text}</text></svg>"#,
                );
                if !caption.is_empty() {
                    let _ = writeln!(
                        controls,
                        r#"<text x="{:.2}" y="{:.2}">{caption}</text>"#,
                        label_x, baseline
                    );
                }
            }
            Value::Button => {
                let [x, y, width, height] = c.button_rect(id);
                let (x, y) = widget_position(id).unwrap_or((x, y));
                let caption = escape(c.button_caption(id));
                let _ = writeln!(
                    controls,
                    r##"<rect x="{x:.2}" y="{y:.2}" width="{width:.2}" height="{height:.2}" rx="4" fill="#e6e6e6" stroke="#777777"/>"##,
                );
                let _ = writeln!(
                    controls,
                    r#"<text x="{:.2}" y="{:.2}" font-size="{}" text-anchor="middle">{caption}</text>"#,
                    x + width / 2.0,
                    y + (height + 10.0) / 2.0,
                    crate::kernel::control::BUTTON_FONT_SIZE
                );
            }
            Value::Text => {
                let Some((source, style)) = c
                    .text(id)
                    .filter(|text| !text.is_empty())
                    .zip(c.text_presentation(id))
                else {
                    continue;
                };
                let Some((x, y)) = style.pixel_anchor(c, |x, y| (sx(x), sy(y))) else {
                    continue;
                };
                let size = style.drawing_size(16.0);
                if style.latex {
                    let formula = geo_latex::layout(
                        source,
                        size,
                        geo_latex::Style::Display,
                        geo_latex::Face {
                            bold: style.bold,
                            italic: style.italic,
                            monospace: false,
                        },
                    );
                    let [x, y] =
                        style.aligned_top_left([x as f32, y as f32], formula.size(), 0.0, 0.0);
                    geo_latex::write_svg(
                        &mut texts,
                        &formula,
                        f64::from(x),
                        f64::from(y),
                        TEXT_COLOR,
                    );
                } else {
                    let metrics = geo_latex::plain_metrics(
                        source,
                        size,
                        style.serif,
                        style.bold,
                        style.italic,
                    );
                    let [x, y] = style.aligned_top_left(
                        [x as f32, y as f32],
                        [metrics.width, metrics.height],
                        metrics.line_height,
                        0.0,
                    );
                    let font_family = if style.serif {
                        r#" font-family="serif""#
                    } else {
                        ""
                    };
                    let font_style = if style.italic { "italic" } else { "normal" };
                    let weight = if style.bold { "bold" } else { "normal" };
                    for (row, line) in source.lines().enumerate() {
                        let y = y + row as f32 * metrics.line_height;
                        let _ = writeln!(
                            texts,
                            r#"<text x="{x:.2}" y="{y:.2}" font-size="{size:.2}" font-style="{font_style}" font-weight="{weight}"{font_family} fill="{}" xml:space="preserve">{}</text>"#,
                            hex(TEXT_COLOR),
                            escape(line)
                        );
                    }
                }
            }
            Value::Point { .. }
            | Value::Vector { .. }
            | Value::Circle { .. }
            | Value::Number(_)
            | Value::FunctionNVar
            | Value::HomogeneousPoint { .. }
            | Value::NormalizedPointAtInfinity { .. }
            | Value::UndefinedLine { .. }
            | Value::Image
            | Value::PieChart
            | Value::Undefined => {}
        }
    }

    let _ = writeln!(
        out,
        r##"<g fill="#8b5a2b" fill-opacity="0.1" stroke="none">"##
    );
    out.push_str(&polygons);
    let _ = writeln!(out, "</g>");
    if !angles.is_empty() {
        let _ = writeln!(
            out,
            r##"<g fill="#2e7d32" fill-opacity="0.1" stroke="#2e7d32" stroke-width="1.5">"##
        );
        out.push_str(&angles);
        let _ = writeln!(out, "</g>");
    }
    let _ = writeln!(out, r##"<g stroke="#9aa0a6" stroke-width="1">"##);
    out.push_str(&lines);
    let _ = writeln!(out, "</g>");
    let _ = writeln!(
        out,
        r##"<g stroke="#1a73e8" stroke-width="1.5" fill="none">"##
    );
    out.push_str(&circles);
    let _ = writeln!(out, "</g>");
    let _ = writeln!(out, r##"<g stroke="#202124" stroke-width="2">"##);
    out.push_str(&segments);
    let _ = writeln!(out, "</g>");
    let _ = writeln!(
        out,
        r##"<g font-family="sans-serif" font-size="14" fill="#202124">"##
    );
    out.push_str(&points);
    out.push_str(&texts);
    out.push_str(&controls);
    let _ = writeln!(out, "</g>");
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace(
            |ch: char| {
                ch < ' ' && !matches!(ch, '\t' | '\r' | '\n')
                    || matches!(ch, '\u{fffe}' | '\u{ffff}')
            },
            "\u{fffd}",
        )
}

/// The path of a turtle and the animal (`DrawTurtle`).
fn write_turtle(
    turtle: &crate::kernel::turtle::Turtle,
    out: &mut String,
    bounds: [f64; 4],
    place: impl Fn(f64, f64) -> (f64, f64),
) {
    use crate::kernel::turtle::drawing::PEN_COLOR;
    let pen = hex(PEN_COLOR);
    let mut lines = String::new();
    let Some(pose) = turtle.runs(place, bounds, |run| {
        let _ = write!(lines, r#"<polyline points=""#);
        for (x, y) in run {
            let _ = write!(lines, "{x:.2},{y:.2} ");
        }
        let _ = writeln!(lines, r#"" fill="none" stroke="{pen}" stroke-width="1"/>"#);
    }) else {
        return;
    };
    out.push_str(&lines);
    let [left, top, right, bottom] = bounds;
    if !(pose.at.0 > left - 32.0
        && pose.at.0 < right + 32.0
        && pose.at.1 > top - 32.0
        && pose.at.1 < bottom + 32.0)
    {
        return;
    }
    for [(x1, y1), (x2, y2)] in pose.legs() {
        let _ = writeln!(
            out,
            r#"<line x1="{x1:.2}" y1="{y1:.2}" x2="{x2:.2}" y2="{y2:.2}" stroke="{pen}" stroke-width="2"/>"#,
        );
    }
    let degrees = -pose.angle.to_degrees();
    for ellipse in pose.ellipses() {
        let ((x, y), (rx, ry)) = (ellipse.center, ellipse.radii);
        let stroke = if ellipse.outlined { &pen } else { "none" };
        let _ = writeln!(
            out,
            r#"<ellipse cx="{x:.2}" cy="{y:.2}" rx="{rx:.2}" ry="{ry:.2}" transform="rotate({degrees:.2} {x:.2} {y:.2})" fill="{}" stroke="{stroke}" stroke-width="1"/>"#,
            hex(ellipse.fill),
        );
    }
}

fn write_angle(
    angles: &mut String,
    g: crate::kernel::angle::AngleGeometry,
    scale: f64,
    to_screen: impl FnOnce(f64, f64) -> (f64, f64),
) {
    let radius = g.radius(scale);
    if radius <= 0.0 {
        return;
    }
    let (cx, cy) = to_screen(g.center.0, g.center.1);
    let at = |a: f64, r: f64| (cx + r * a.cos(), cy - r * a.sin());
    let _ = write!(angles, r#"<path d="M {cx:.2},{cy:.2}"#);
    if g.is_right() {
        let side = radius * std::f64::consts::FRAC_1_SQRT_2;
        let a = at(g.start, side);
        let b = at(g.start + g.sweep / 2.0, radius);
        let d = at(g.start + g.sweep, side);
        for (x, y) in [a, b, d] {
            let _ = write!(angles, " L {x:.2},{y:.2}");
        }
    } else {
        let (x, y) = at(g.start, radius);
        let _ = write!(angles, " L {x:.2},{y:.2}");
        // Two arcs are required when the endpoints coincide.
        let sections = if g.sweep == std::f64::consts::TAU {
            2
        } else {
            1
        };
        let sweep = g.sweep / f64::from(sections);
        let large = u8::from(sweep > std::f64::consts::PI);
        for i in 1..=sections {
            let (x, y) = at(g.start + f64::from(i) * sweep, radius);
            let _ = write!(
                angles,
                " A {radius:.2},{radius:.2} 0 {large} 0 {x:.2},{y:.2}"
            );
        }
    }
    let _ = writeln!(angles, r#" Z"/>"#);
}

/// The pieces of a locus into `out` (the segments group): every run of
/// samples joined by `line_to` as a polyline, and a run of a single sample
/// as the round cap of the stroke, a dot — the drawing draws one too
/// (`CurvePlotterUtils.moveTo`; a polyline of one point would be nothing).
fn write_locus(
    points: &[crate::LocusPoint],
    out: &mut String,
    at: impl Fn(f64, f64) -> (f64, f64),
) {
    let mut run: Vec<(f64, f64)> = Vec::new();
    fn flush(run: &mut Vec<(f64, f64)>, out: &mut String) {
        match run.as_slice() {
            [] => {}
            // the round cap of the 2 px stroke, like the drawing's dot
            &[(x, y)] => {
                let _ = writeln!(
                    out,
                    r##"<circle cx="{x:.2}" cy="{y:.2}" r="1" fill="#202124"/>"##
                );
            }
            _ => {
                let mut pts = String::new();
                for &(x, y) in run.iter() {
                    let _ = write!(pts, "{x:.2},{y:.2} ");
                }
                let _ = writeln!(
                    out,
                    r##"<polyline points="{}" fill="none"/>"##,
                    pts.trim_end()
                );
            }
        }
        run.clear();
    }
    for p in points {
        if !p.line_to {
            flush(&mut run, out);
        }
        // an undefined point (NaN) is a break too
        if p.x.is_finite() && p.y.is_finite() {
            run.push(at(p.x, p.y));
        } else {
            flush(&mut run, out);
        }
    }
    flush(&mut run, out);
}

/// A pen stroke as one path with round caps, from the path operations of
/// [`crate::algo::stroke::StrokeData::path`]; a lone point is a line to
/// itself, which the round cap shows as a dot.
fn write_stroke(
    stroke: &crate::algo::stroke::StrokeData,
    out: &mut String,
    at: impl Fn(f64, f64) -> (f64, f64),
) {
    use crate::algo::stroke::PathOp;
    let mut d = String::new();
    for op in stroke.path() {
        let _ = match op {
            PathOp::Move([x, y]) => {
                let (x, y) = at(x, y);
                write!(d, "M{x:.2} {y:.2}")
            }
            PathOp::Line([x, y]) => {
                let (x, y) = at(x, y);
                write!(d, "L{x:.2} {y:.2}")
            }
            PathOp::Quad([cx, cy], [x, y]) => {
                let ((cx, cy), (x, y)) = (at(cx, cy), at(x, y));
                write!(d, "Q{cx:.2} {cy:.2} {x:.2} {y:.2}")
            }
            PathOp::Cubic([ax, ay], [bx, by], [x, y]) => {
                let ((ax, ay), (bx, by), (x, y)) = (at(ax, ay), at(bx, by), at(x, y));
                write!(d, "C{ax:.2} {ay:.2} {bx:.2} {by:.2} {x:.2} {y:.2}")
            }
        };
    }
    if !d.is_empty() {
        let _ = writeln!(
            out,
            r##"<path d="{d}" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"##
        );
    }
}

/// The points of an arc or sector, sampled from its start to its end
/// parameter on its circle or ellipse; a sector also runs through the
/// centre at both ends. A part that degenerated to a segment is that
/// segment; any other degenerate part gives no points (an arc of two rays
/// has no finite value and is not drawn).
fn arc_path(a: &crate::algo::arc::ArcData) -> Vec<(f64, f64)> {
    use crate::algo::conic_nd::ConicType;
    const N: usize = 120;
    let d = &a.conic;
    match d.ty {
        ConicType::Circle | ConicType::Ellipse => {
            let [e0, e1] = d.eigenvec;
            let [bx, by] = d.midpoint;
            let [ha, hb] = d.half_axes;
            // more samples for a longer part, at least a few
            let n = ((N as f64 * a.extent / std::f64::consts::TAU).ceil() as usize).max(4);
            let mut path: Vec<(f64, f64)> = (0..=n)
                .map(|i| {
                    let t = a.start + a.extent * i as f64 / n as f64;
                    let (u, v) = (ha * t.cos(), hb * t.sin());
                    (bx + u * e0[0] + v * e1[0], by + u * e0[1] + v * e1[1])
                })
                .collect();
            if a.sector {
                path.insert(0, (bx, by));
                path.push((bx, by));
            }
            path
        }
        ConicType::ParallelLines if !a.sector && a.positive => {
            a.segment().map(|[p, q]| vec![p, q]).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// Writes each path, already in pixels, as an open polyline.
fn write_paths(out: &mut String, paths: &[crate::plot::Path]) {
    for path in paths {
        if let Some(&(x, y)) = path
            .first()
            .filter(|point| path.iter().all(|p| p == *point))
        {
            let _ = writeln!(
                out,
                r#"<path d="M{x:.2} {y:.2}L{x:.2} {y:.2}" fill="none" stroke-linecap="round"/>"#
            );
            continue;
        }
        let mut pts = String::new();
        for &(x, y) in path {
            let _ = write!(pts, "{x:.2},{y:.2} ");
        }
        let _ = writeln!(
            out,
            r##"<polyline points="{}" fill="none"/>"##,
            pts.trim_end()
        );
    }
}

fn write_inequality(
    polygons: &mut String,
    segments: &mut String,
    c: &Construction,
    id: Id,
    frame: &crate::plot::Frame,
) {
    let drawing = crate::plot::inequality::draw(c, id, frame);
    for (border, strict) in drawing.borders {
        let dash = if strict {
            r#" stroke-dasharray="6 4""#
        } else {
            ""
        };
        let _ = write!(segments, "<polyline fill=\"none\"{dash} points=\"");
        for (x, y) in border {
            let _ = write!(segments, "{x:.2},{y:.2} ");
        }
        let _ = writeln!(segments, "\"/>");
    }
    if drawing.fill.is_empty() {
        return;
    }
    let _ = write!(polygons, r#"<path class="inequality" d=""#);
    for polygon in drawing.fill {
        let (x, y) = polygon[0];
        let _ = write!(polygons, "M{x:.2},{y:.2}");
        for &(x, y) in &polygon[1..] {
            let _ = write!(polygons, "L{x:.2},{y:.2}");
        }
        polygons.push('Z');
    }
    let _ = writeln!(polygons, r#""/>"#);
}

#[cfg(test)]
mod angle_tests {
    use super::*;

    #[test]
    fn angle_paths_use_the_right_square_and_a_counterclockwise_reflex_arc() {
        let c = crate::script::load(
            "A = (2, 0)\nB = (0, 0)\nC = (0, 2)\nright = Angle(A, B, C)\nreflex = Angle(C, B, A)\nn = Angle(2)\n",
        ).unwrap();
        let svg = render(
            &c,
            View {
                xmin: -4.0,
                ymin: -4.0,
                xmax: 4.0,
                ymax: 4.0,
            },
            400,
            400,
        );
        assert_eq!(svg.matches("<path").count(), 2);
        assert!(svg.contains("M 200.00,200.00 L 221.21,200.00 L 221.21,178.79 L 200.00,178.79 Z"));
        assert!(svg.contains("A 30.00,30.00 0 1 0 230.00,200.00 Z"));
    }

    /// A piece of a locus with a single sample is drawn as the dot of its
    /// stroke cap, not dropped (`DrawLocus` draws one as a dot).
    #[test]
    fn a_lone_locus_sample_is_drawn_as_a_dot() {
        use crate::LocusPoint;
        let points = [
            LocusPoint {
                x: 10.0,
                y: 20.0,
                line_to: false,
            },
            LocusPoint {
                x: 30.0,
                y: 20.0,
                line_to: true,
            },
            // a lone point, then an undefined stretch, then a lone point
            LocusPoint {
                x: 50.0,
                y: 40.0,
                line_to: false,
            },
            LocusPoint {
                x: f64::NAN,
                y: f64::NAN,
                line_to: true,
            },
            LocusPoint {
                x: 60.0,
                y: 41.0,
                line_to: false,
            },
        ];
        let mut out = String::new();
        write_locus(&points, &mut out, |x, y| (x, y));
        assert_eq!(out.matches("<polyline").count(), 1, "{out}");
        assert_eq!(out.matches("<circle").count(), 2, "{out}");
        assert!(
            out.contains(r##"<circle cx="50.00" cy="40.00" r="1" fill="#202124"/>"##),
            "{out}"
        );
        assert!(
            out.contains(r#"<polyline points="10.00,20.00 30.00,20.00""#),
            "{out}"
        );
    }
}

#[cfg(test)]
mod chart_export_tests {
    use super::*;

    #[test]
    fn step_endpoints_follow_the_paths_and_keep_separate_rims() {
        // DrawBarGraph draws the whole collection of paths, then all
        // left points and finally all right points. See saved-chart-pixels-010.
        let mut c = crate::script::load(
        "n = 3\nL = Sequence((k,1),k,1,n)\ng = StepGraph(L, false, -2)\ns = StickGraph({(2,1)})\nh = StepGraph(L,true,2)",
    ).unwrap();
        let render_marks = |c: &crate::Construction, label: &str| {
            let svg = render(
                c,
                View {
                    xmin: 0.,
                    xmax: 4.,
                    ymin: -1.,
                    ymax: 3.,
                },
                400,
                400,
            );
            let part = svg
                .split_once(&format!("data-label=\"{label}\""))
                .unwrap()
                .1;
            part.split_once("</g>").unwrap().0.to_owned()
        };
        for (name, width) in [("g", 14), ("h", 2), ("s", 8)] {
            let id = c.id(name).unwrap();
            let mut style = c.drawing_style(id);
            style.line_thickness = width;
            c.set_drawing_style(id, style);
        }
        let check = |c: &crate::Construction| {
            for (name, radius, fill) in [("g", 7, "#2e7d32"), ("h", 3, "none")] {
                let svg = render_marks(c, name);
                let first = svg.find("<circle").unwrap();
                assert!(svg.rfind("<line").unwrap() < first, "{svg}");
                let dots: Vec<_> = svg
                    .split("<circle ")
                    .skip(1)
                    .map(|s| s.split_once("/>").unwrap().0)
                    .collect();
                assert_eq!(dots.len(), 5, "{svg}");
                for (i, dot) in dots.iter().enumerate() {
                    let left = i < 3;
                    let hollow = left == (fill == "none");
                    let color = if hollow { "none" } else { "#2e7d32" };
                    let width = if hollow { f64::from(radius) / 2. } else { 1. };
                    assert!(dot.contains(&format!("r=\"{radius}\"")), "{dot}");
                    assert!(dot.contains(&format!("fill=\"{color}\"")), "{dot}");
                    assert!(dot.contains(&format!("stroke-width=\"{width}\"")), "{dot}");
                    assert_eq!(dot.contains("stroke=\"#000000\""), !hollow, "{dot}");
                }
                for i in [1, 2] {
                    assert_eq!(
                        dots[i].split_once(" r=").unwrap().0,
                        dots[i + 2].split_once(" r=").unwrap().0
                    );
                }
            }
        };
        check(&c);
        let n = c.id("n").unwrap();
        c.set_number(n, 1.).unwrap();
        for label in ["g", "h"] {
            let svg = render_marks(&c, label);
            assert!(!svg.contains("<circle") && !svg.contains("<line"), "{svg}");
            assert_eq!(c.chart(c.id(label).unwrap()).unwrap().parts(), 1);
        }
        assert!(render_marks(&c, "s").contains("r=\"5\""));
        c.set_number(n, 3.).unwrap();
        check(&c);
    }

    #[test]
    fn exports_chart_marks() {
        let c = crate::script::load(
            "f(x) = x\ngraph = LineGraph({-3, 3}, {0, 0})\npie = PieChart({1, 2})\nbars = BarChart({1, 2}, {2, 3})\nzeroWidth = BarChart({1, 2}, 0)\nbox = BoxPlot(0, 1, {1, 2, 3})\ndots = DotPlot({1, 2, 3})",
        ).unwrap();
        let svg = render(&c, View::fit(&c), 640, 480);
        for label in ["pie", "bars", "box", "dots"] {
            assert!(svg.contains(&format!(r#"data-label="{label}""#)), "{svg}");
        }
        assert!(svg.contains("<path") && svg.contains("<rect") && svg.contains("<circle"));
        let (_, zero_width) = svg.split_once(r#"data-label="zeroWidth""#).unwrap();
        assert!(zero_width.split_once("</g>").unwrap().0.contains("<line"));

        let pie = svg.find(r#"data-label="pie""#).unwrap();
        let function = svg.find("<polyline").unwrap();
        let graph = svg.find(r#"data-label="graph""#).unwrap();
        assert!(pie < function && function < graph);
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;

    #[test]
    fn slider_track_and_knob_follow_the_view_scale_and_value() {
        let c = crate::script::load(
            "a = Slider(0, 8, 0.5)\na = 2\n\
             $sliderStyle(_61, false, 0, 0, 2, true, false, _, 0.5)\n\
             b = Slider(0, 8)\nb = 6\n\
             $sliderStyle(_62, true, 30, 160, 100, false, false, _, _)\n\
             k = 2",
        )
        .unwrap();
        let svg = render(
            &c,
            View {
                xmin: -5.0,
                xmax: 5.0,
                ymin: -5.0,
                ymax: 5.0,
            },
            200,
            200,
        );
        assert!(svg.contains(r#"x1="100.00" y1="100.00" x2="140.00" y2="100.00""#));
        assert!(svg.contains(r#"cx="110.00" cy="100.00""#));
        assert!(svg.contains(r#"x1="30.00" y1="160.00" x2="30.00" y2="60.00""#));
        assert!(svg.contains(r#"cx="30.00" cy="85.00""#));
        assert!(svg.contains(">a = 2</text>"));
        assert!(!svg.contains(">k = 2</text>"));
    }
}

#[cfg(test)]
#[test]
fn fit_line_svg_draws_the_large_diagonal_and_skips_the_infinite_offset() {
    let c = crate::script::load(
        "t = 9*10^153\ng = FitLine({(-t,-t),(t,t)})\nu = 2^341\nh = FitLine({(0,4*u),(u,5*u)})",
    )
    .unwrap();
    let view = View {
        xmin: -5.0,
        xmax: 5.0,
        ymin: -5.0,
        ymax: 5.0,
    };
    let svg = |label: &str| render_visible(&c, view, 400, 300, |id| c.label(id) == label);
    let diagonal = svg("g");
    assert!(
        diagonal.contains(r#"<line x1="500.00" y1="-150.00" x2="-100.00" y2="450.00"/>"#),
        "{diagonal}"
    );
    assert!(!svg("h").contains("<line "));
}

#[cfg(test)]
#[test]
fn input_box_svg_draws_at_saved_position_with_escaped_text() {
    let c = crate::script::load("note = \"x < y\"\nfield = $inputBox(note, _)").unwrap();
    let id = c.id("field").unwrap();
    let svg = render_visible_with_label_offsets(
        &c,
        View::fit(&c),
        400,
        300,
        |_| true,
        |object| (object == id).then_some((48.0, 64.0)),
    );
    let x = 48.0 + c.input_box_rect(id)[0] - 30.0;
    assert!(svg.contains(&format!("<rect x=\"{x:.2}\" y=\"64.00\"")));
    assert!(svg.contains("<text x=\"48.00\" y=\"84.00\">field</text>"));
    assert!(svg.contains(">x &lt; y</text>"));
}

#[cfg(test)]
#[test]
fn canvas_list_svg_draws_anonymous_points_only() {
    let c = crate::script::load("A = (0, 0)\nl = {A, (1, 2), (3, 4)}\nn = {1, 2}").unwrap();
    let view = View::fit(&c);
    let render =
        |labels: &[&str]| render_visible(&c, view, 400, 300, |id| labels.contains(&c.label(id)));
    assert_eq!(render(&["A", "l", "n"]).matches("<circle ").count(), 3);
    assert_eq!(render(&["l"]).matches("<circle ").count(), 2);
    assert_eq!(render(&["n"]).matches("<circle ").count(), 0);
}

#[cfg(test)]
#[test]
fn svg_renders_the_left_and_right_branches_of_a_fractional_power() {
    let c = crate::script::load("f(x)=x^(2/3)\nM={f}").unwrap();
    let view = View {
        xmin: -4.0,
        xmax: 4.0,
        ymin: -4.0,
        ymax: 4.0,
    };
    let svg = render_visible(&c, view, 400, 400, |id| c.label(id) == "f");
    let xs: Vec<f64> = svg
        .split(r#"<polyline points=""#)
        .skip(1)
        .flat_map(|line| line.split('"').next().unwrap().split_whitespace())
        .map(|pair| pair.split_once(',').unwrap().0.parse().unwrap())
        .collect();
    assert!(xs.iter().any(|&x| x < 190.0));
    assert!(xs.iter().any(|&x| x > 210.0));
}

#[cfg(test)]
#[test]
fn canvas_remaining_svg_draws_a_cartesian_curve_and_a_boolean_region() {
    let c =
        crate::script::load("curve = Curve(t, t^2, t, -2, 2)\nregion(x,y) = y > x\nf(x,y) = x + y")
            .unwrap();
    let view = View::fit(&c);
    let svg = |label: &str| render_visible(&c, view, 400, 300, |id| c.label(id) == label);
    assert!(svg("curve").contains("<polyline"));
    assert!(svg("region").contains("class=\"inequality\""));
    assert!(!svg("f").contains("class=\"inequality\""));
}

#[test]
fn canvas_svg_has_every_region_and_shares_the_list_limit_across_layers() {
    use std::fmt::Write as _;

    let mut script = String::new();
    for i in 0..18 {
        writeln!(script, "L{i} = Sequence((k/100, 0), k, 1, 4096)").unwrap();
    }
    for i in 0..16 {
        writeln!(script, "region{i}(x,y) = y > x + {}", i as f64 / 10.0).unwrap();
    }
    let mut c = crate::script::load(&script).unwrap();
    for label in (9..18)
        .map(|i| format!("L{i}"))
        .chain((8..16).map(|i| format!("region{i}")))
    {
        let id = c.id(&label).unwrap();
        let mut style = c.drawing_style(id);
        style.layer = 1;
        c.set_drawing_style(id, style);
    }
    let svg = render(&c, View::fit(&c), 800, 600);
    assert_eq!(svg.matches("class=\"inequality\"").count(), 16);
    assert_eq!(svg.matches("<circle ").count(), 65_536);
}

#[cfg(test)]
#[test]
fn vector_svg_projects_the_live_anchor_and_fits_both_ends() {
    let mut c = crate::script::load("A = (2,3)\nv = (3,1)").unwrap();
    let v = c.id("v").unwrap();
    let set = |c: &mut Construction, attrs: &[(&str, &str)]| {
        let mut style = c.appearance(v).clone();
        style.file_tags.insert(
            "startPoint".into(),
            attrs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        );
        c.set_appearance(v, style).unwrap();
    };
    let draw = |c: &Construction| {
        render(
            c,
            View {
                xmin: 0.,
                xmax: 10.,
                ymin: 0.,
                ymax: 10.,
            },
            500,
            500,
        )
    };
    set(&mut c, &[("exp", "A")]);
    assert!(draw(&c).contains(r#"<line x1="100.00" y1="350.00""#));
    assert!(draw(&c).contains(r#"<polygon points="250.00,300.00 "#));
    set(&mut c, &[("x", "40"), ("y", "16"), ("z", "2")]);
    let view = View::fit(&c);
    assert!(
        view.xmin > 0. && view.xmax > 23. && view.ymax > 9.,
        "{view:?}"
    );
    set(&mut c, &[("x", "1"), ("y", "1"), ("z", "0")]);
    assert!(draw(&c).contains(r#"<line x1="0.00" y1="500.00""#));
    assert!(draw(&c).contains(r#"<polygon points="150.00,450.00 "#));
    set(&mut c, &[("exp", "(0/0, 1)")]);
    assert!(!draw(&c).contains("<polygon points="));
}

#[cfg(test)]
#[test]
fn vector_svg_limits_the_filled_head_to_the_shaft_and_scales_with_thickness() {
    let mut c = crate::script::load("v = (1,0)\nw = (5,0)").unwrap();
    let w = c.id("w").unwrap();
    let mut style = c.drawing_style(w);
    style.line_thickness = 8;
    c.set_drawing_style(w, style);
    let svg = render(
        &c,
        View {
            xmin: -1.,
            xmax: 9.,
            ymin: -5.,
            ymax: 5.,
        },
        100,
        100,
    );
    assert!(
        svg.contains(r#"x1="10.00" y1="50.00" x2="10.00" y2="50.00""#),
        "{svg}"
    );
    assert!(svg.contains(r#"<polygon points="20.00,50.00 10.00,52.50 10.00,47.50""#));
    assert!(svg.contains(r#"x2="36.00" y2="50.00" stroke-width="4.00""#));
    assert!(svg.contains(r#"<polygon points="60.00,50.00 36.00,56.00 36.00,44.00""#));
}

#[cfg(test)]
#[test]
fn vector_svg_keeps_the_zero_shaft_at_its_anchor_without_a_head() {
    let c = crate::script::load("A = (2,3)\nv = Vector(A,A)").unwrap();
    let svg = render(
        &c,
        View {
            xmin: 0.,
            xmax: 10.,
            ymin: 0.,
            ymax: 10.,
        },
        100,
        100,
    );
    assert!(
        svg.contains(r#"<line x1="20.00" y1="70.00" x2="20.00" y2="70.00" stroke-width="#),
        "{svg}"
    );
    assert!(!svg.contains("<polygon") && !svg.contains("<polyline"));
}
