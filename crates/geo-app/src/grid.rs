// The decoration follows GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/DrawAxis.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/DrawGrid.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The grid, the axes with arrow heads and the tick numbers.

use crate::draw::appearance;
use crate::interact::ViewTransform;
use crate::theme;
use crate::ticks;
use eframe::egui::{pos2, vec2, Color32, FontId, Mesh, Painter, Pos2, Rect};
use eframe::egui::{Shape, Stroke, TextFormat, Vec2};
use geo_app_core::app::Decor;
use geo_app_core::options::{Axis, Plane};

/// The size of the axis numbers at the default font size of 16 points; they
/// follow the font size of the document (`EuclidianView.initFontCoords`).
const TICK_FONT: f32 = 16.0;

/// Lines closer than this many pixels are not drawn, nor are dots, dashes
/// and circles closer than `SPARSE`.
const DENSE: f64 = 2.0;
const SPARSE: f64 = 8.0;

/// A circle of the polar grid with a bigger radius is not drawn.
const MAX_RADIUS: f64 = 1e4;

fn crisp(v: f64) -> f32 {
    (v.round() + 0.5) as f32
}

fn color(saved: Option<[u8; 3]>, program: Color32) -> Color32 {
    saved.map_or(program, |[r, g, b]| Color32::from_rgb(r, g, b))
}

/// The fill of the graphics view.
pub fn background(plane: &Plane) -> Color32 {
    color(plane.background, theme::WHITE)
}

struct Canvas<'a> {
    painter: &'a Painter,
    rect: Rect,
    t: &'a ViewTransform,
    line_style: i32,
}

impl Canvas<'_> {
    fn at(&self, sx: f64, sy: f64) -> Pos2 {
        self.rect.min + vec2(sx as f32, sy as f32)
    }

    fn world(&self, x: f64, y: f64) -> Pos2 {
        let (sx, sy) = self.t.world_to_screen(x, y);
        self.at(sx, sy)
    }

    fn line(&self, a: Pos2, b: Pos2, stroke: Stroke, spacing: f64) {
        let style = if spacing < SPARSE { 0 } else { self.line_style };
        appearance::line(self.painter, [a, b], stroke, style);
    }

    fn vline(&self, sx: f64, stroke: Stroke, spacing: f64) {
        let x = self.rect.min.x + crisp(sx);
        let (top, bottom) = (self.rect.top(), self.rect.bottom());
        self.line(pos2(x, top), pos2(x, bottom), stroke, spacing);
    }

    fn hline(&self, sy: f64, stroke: Stroke, spacing: f64) {
        let y = self.rect.min.y + crisp(sy);
        let (left, right) = (self.rect.left(), self.rect.right());
        self.line(pos2(left, y), pos2(right, y), stroke, spacing);
    }

    /// The lines of a cartesian grid, `steps` apart.
    fn lines(&self, steps: [f64; 2], stroke: Stroke) {
        let v = self.t.view();
        let spacing = steps[0] * self.t.xscale();
        if spacing >= DENSE {
            for i in ticks::multiples(v.xmin, v.xmax, steps[0]) {
                let sx = self.t.world_to_screen(i as f64 * steps[0], 0.0).0;
                self.vline(sx, stroke, spacing);
            }
        }
        let spacing = steps[1] * self.t.yscale();
        if spacing >= DENSE {
            for i in ticks::multiples(v.ymin, v.ymax, steps[1]) {
                let sy = self.t.world_to_screen(0.0, i as f64 * steps[1]).1;
                self.hline(sy, stroke, spacing);
            }
        }
    }

    fn dots(&self, steps: [f64; 2], color: Color32, radius: f32) {
        let v = self.t.view();
        if steps[0] * self.t.xscale() < SPARSE || steps[1] * self.t.yscale() < SPARSE {
            return;
        }
        let mut mesh = Mesh::default();
        for i in ticks::multiples(v.xmin, v.xmax, steps[0]) {
            for j in ticks::multiples(v.ymin, v.ymax, steps[1]) {
                let center = self.world(i as f64 * steps[0], j as f64 * steps[1]);
                mesh.add_colored_rect(
                    Rect::from_center_size(center, Vec2::splat(2.0 * radius)),
                    color,
                );
            }
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// `DrawGrid.drawIsometricGrid`: vertical lines and both diagonals.
    fn isometric(&self, step: f64, stroke: Stroke) {
        let v = self.t.view();
        let root3 = 3.0f64.sqrt();
        let across = step * root3 / 2.0;
        let spacing = across * self.t.xscale();
        if spacing < DENSE || step * self.t.yscale() < DENSE {
            return;
        }
        for i in ticks::multiples(v.xmin, v.xmax, across) {
            let sx = self.t.world_to_screen(i as f64 * across, 0.0).0;
            self.vline(sx, stroke, spacing);
        }
        for slope in [1.0 / root3, -1.0 / root3] {
            let rise = [v.xmin * slope, v.xmax * slope];
            let low = v.ymin - rise[0].max(rise[1]);
            let high = v.ymax - rise[0].min(rise[1]);
            for i in ticks::multiples(low, high, step) {
                let y = i as f64 * step;
                let a = self.world(v.xmin, y + rise[0]);
                let b = self.world(v.xmax, y + rise[1]);
                self.line(a, b, stroke, spacing);
            }
        }
    }

    /// `DrawGrid.drawPolarGrid`: circles and rays about the origin.
    fn polar(&self, step: f64, angle: f64, stroke: Stroke) {
        let v = self.t.view();
        let (sx, sy) = (self.t.xscale(), self.t.yscale());
        let far = [v.xmin, v.xmax]
            .into_iter()
            .flat_map(|x| [v.ymin, v.ymax].map(|y| x.hypot(y)))
            .fold(0.0, f64::max);
        let near = 0.0f64
            .max(v.xmin)
            .max(-v.xmax)
            .hypot(0.0f64.max(v.ymin).max(-v.ymax));
        if step * sx.min(sy) >= SPARSE && far * sx.max(sy) <= MAX_RADIUS {
            for i in ticks::multiples(near.max(step), far, step) {
                let r = i as f64 * step;
                let n = ((r * sx.max(sy)).sqrt() * 6.0).clamp(24.0, 512.0) as usize;
                let points = (0..n)
                    .map(|k| {
                        let (sin, cos) = (k as f64 / n as f64 * std::f64::consts::TAU).sin_cos();
                        self.world(r * cos, r * sin)
                    })
                    .collect();
                self.painter.add(Shape::closed_line(points, stroke));
            }
        }
        let count = (std::f64::consts::TAU / angle).ceil().min(1500.0) as usize;
        let origin = self.world(0.0, 0.0);
        for k in 0..count {
            let theta = k as f64 * angle;
            if theta >= std::f64::consts::TAU - 1e-9 {
                break;
            }
            let end = self.world(far * theta.cos(), far * theta.sin());
            self.line(origin, end, stroke, SPARSE);
        }
    }
}

/// The caption of the tick `index * step` with the unit of the axis.
fn caption(index: i64, step: f64, axis: &Axis) -> String {
    let value = index as f64 * step;
    let pi = std::f64::consts::PI;
    if axis.unit == "π" || (axis.distance.is_some() && is_fraction_of_pi(step)) {
        for parts in [1.0f64, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0] {
            let count = value / pi * parts;
            if (count - count.round()).abs() > 1e-8 {
                continue;
            }
            let count = match count.round() {
                1.0 => String::new(),
                -1.0 => "-".into(),
                count => format!("{count}"),
            };
            return match parts as u8 {
                1 => format!("{count}π"),
                parts => format!("{count}π/{parts}"),
            };
        }
    }
    let mut text = match axis.distance {
        // a step of one's own has the digits it needs
        Some(_) => crate::describe::n2(value),
        None => ticks::caption(index, step),
    };
    if axis.unit != "π" {
        text.push_str(axis.unit);
    }
    text
}

fn is_fraction_of_pi(step: f64) -> bool {
    let count = step / std::f64::consts::PI * 24.0;
    (count - count.round()).abs() < 1e-8 && count >= 0.5
}

/// Paints the decoration; `numbering_px` is `Metrics::numbering_px` (the
/// major lines are the axis numbering step apart).
pub fn paint(
    painter: &Painter,
    rect: Rect,
    t: &ViewTransform,
    decor: Decor,
    plane: &Plane,
    numbering_px: f64,
) {
    let (w, h) = (rect.width() as f64, rect.height() as f64);
    let v = t.view();
    // Each axis takes its own steps (`setAxesIntervals` per axis, spec D1).
    let scales = [t.xscale(), t.yscale()];
    let numbering = plane.numbering(scales, numbering_px);
    let steps = plane.grid_steps(numbering);
    let canvas = Canvas {
        painter,
        rect,
        t,
        line_style: plane.grid_line,
    };
    if decor.grid {
        let width = if plane.grid_bold { 2.0 } else { 1.0 };
        let major = Stroke::new(width, color(plane.grid_color, theme::GRID_MAJOR));
        match plane.grid {
            1 => canvas.isometric(steps[0], major),
            2 => canvas.polar(steps[0], plane.grid_angle, major),
            4 => canvas.dots(steps, major.color, width + 0.5),
            kind => {
                if kind == 3 {
                    let minor = match plane.grid_color {
                        Some(_) => major.color.gamma_multiply(0.25),
                        None => theme::GRID_MINOR,
                    };
                    canvas.lines(steps.map(|step| step / 5.0), Stroke::new(width, minor));
                }
                canvas.lines(steps, major);
            }
        }
    }
    if !decor.axes {
        return;
    }
    let [x_axis, y_axis] = plane.shown_axes();
    let text = color(plane.axes_color, theme::TICK_TEXT);
    let tick_font = TICK_FONT * crate::describe::font_size() / 16.0;
    let font = FontId::proportional(tick_font);
    let galley_of = |s: String| painter.layout_no_wrap(s, font.clone(), text);
    // The x axis lies at the height `cross` of its own, the y axis too.
    let (ox, oy) = t.world_to_screen(plane.axes[1].cross, plane.axes[0].cross);
    let ay = if plane.axes[0].stick {
        h - f64::from(tick_font) - 8.0
    } else {
        oy
    };
    let ax = if plane.axes[1].stick { 34.0 } else { ox };
    let width = if plane.axes_bold { 2.4 } else { 1.2 };
    let stroke = Stroke::new(width, color(plane.axes_color, theme::AXIS));
    let heads = plane.axes_line;
    let (forward, backward, filled) = (heads != 0, heads >= 3, heads == 2 || heads == 4);
    let x_axis_visible = x_axis && (0.0..=h).contains(&ay);
    let y_axis_visible = y_axis && (0.0..=w).contains(&ax);
    let at = |sx, sy| canvas.at(sx, sy);
    let straight = |a, b| painter.line_segment([a, b], stroke);
    let head = |tip, back| arrow(painter, tip, back, stroke, filled);
    if x_axis_visible {
        let from = if plane.axes[0].positive {
            ox.clamp(0.0, w)
        } else {
            0.0
        };
        let y = crisp_y(ay);
        if !plane.axes[0].positive || ox <= w {
            straight(at(from, y), at(w, y));
            if forward {
                head(at(w, y), vec2(-1.0, 0.0));
            }
            if backward && !plane.axes[0].positive {
                head(at(0.0, y), vec2(1.0, 0.0));
            }
        }
    }
    if y_axis_visible {
        let to = if plane.axes[1].positive {
            oy.clamp(0.0, h)
        } else {
            h
        };
        let x = crisp_x(ax);
        if !plane.axes[1].positive || oy >= 0.0 {
            straight(at(x, 0.0), at(x, to));
            if forward {
                head(at(x, 0.0), vec2(0.0, 1.0));
            }
            if backward && !plane.axes[1].positive {
                head(at(x, h), vec2(0.0, -1.0));
            }
        }
    }
    let inside = |r: Rect| {
        r.min.x >= rect.min.x
            && r.max.x <= rect.max.x
            && r.min.y >= rect.min.y
            && r.max.y <= rect.max.y
    };
    let crossing = [plane.axes[1].cross, plane.axes[0].cross];
    // `DrawAxis`: a grid through the numbers stands for the marks.
    let marks = |axis: usize| {
        let style = plane.axes[axis].ticks;
        let bare = !decor.grid || numbering[axis] != steps[axis];
        (bare && style <= 1, bare && style == 0)
    };

    // Numbers along the x axis, under it; at the edge when the axis is out of view.
    let spaced = |axis: usize| numbering[axis] * scales[axis] >= SPARSE;
    if x_axis && spaced(0) {
        let (major, minor) = marks(0);
        let every = label_every(numbering[0] * scales[0]);
        for i in ticks::multiples(v.xmin, v.xmax, numbering[0]) {
            let x = i as f64 * numbering[0];
            if plane.axes[0].positive && x < crossing[0] {
                continue;
            }
            let sx = t.world_to_screen(x, 0.0).0;
            if x_axis_visible {
                tick(
                    major,
                    at(crisp_x(sx), crisp_y(ay)),
                    vec2(0.0, 1.0),
                    4.0,
                    painter,
                    stroke,
                );
                let half = crisp_x(sx + numbering[0] * scales[0] / 2.0);
                tick(
                    minor,
                    at(half, crisp_y(ay)),
                    vec2(0.0, 1.0),
                    2.5,
                    painter,
                    stroke,
                );
            }
            if !plane.axes[0].numbers
                || i % every != 0
                || (y_axis && (x - crossing[0]).abs() < 1e-12)
            {
                continue;
            }
            let g = galley_of(caption(i, numbering[0], &plane.axes[0]));
            let top = (ay + 4.0).clamp(2.0, (h - g.size().y as f64 - 2.0).max(2.0));
            let pos = at(sx, top) - vec2(g.size().x / 2.0, 0.0);
            if inside(Rect::from_min_size(pos, g.size())) {
                painter.galley(pos, g, text);
            }
        }
    }
    // Numbers along the y axis, left of it.
    if y_axis && spaced(1) {
        let (major, minor) = marks(1);
        let every = label_every(numbering[1] * scales[1]);
        for i in ticks::multiples(v.ymin, v.ymax, numbering[1]) {
            let y = i as f64 * numbering[1];
            if plane.axes[1].positive && y < crossing[1] {
                continue;
            }
            let sy = t.world_to_screen(0.0, y).1;
            if y_axis_visible {
                tick(
                    major,
                    at(crisp_x(ax), crisp_y(sy)),
                    vec2(-1.0, 0.0),
                    4.0,
                    painter,
                    stroke,
                );
                let half = crisp_y(sy - numbering[1] * scales[1] / 2.0);
                tick(
                    minor,
                    at(crisp_x(ax), half),
                    vec2(-1.0, 0.0),
                    2.5,
                    painter,
                    stroke,
                );
            }
            if !plane.axes[1].numbers
                || i % every != 0
                || (x_axis && (y - crossing[1]).abs() < 1e-12)
            {
                continue;
            }
            let g = galley_of(caption(i, numbering[1], &plane.axes[1]));
            let right = (ax - 6.0).clamp(
                g.size().x as f64 + 4.0,
                (w - 4.0).max(g.size().x as f64 + 4.0),
            );
            let pos = at(right, sy) - vec2(g.size().x, g.size().y / 2.0);
            if inside(Rect::from_min_size(pos, g.size())) {
                painter.galley(pos, g, text);
            }
        }
    }
    if x_axis_visible && y_axis_visible && plane.axes.iter().all(|axis| axis.numbers && !axis.stick)
    {
        let origin = crossing.map(crate::describe::n2);
        let text_at = |pos, s: &str| {
            let g = galley_of(s.to_owned());
            painter.galley(pos - vec2(g.size().x, 0.0), g, text);
        };
        // both axes cross at one number, or the x axis says where
        if origin[0] == origin[1] {
            text_at(at(ax - 6.0, ay + 4.0), &origin[0]);
        }
    }
    // The names of the axes, at their ends.
    let name = |s: &str| {
        // there is no serif face
        let mut format = TextFormat::simple(font.clone(), text);
        format.italics = plane.italic;
        if plane.bold {
            format.extra_letter_spacing = 0.6;
        }
        let shown: String = s.chars().take(256).collect();
        painter.layout_job(eframe::egui::text::LayoutJob::single_section(shown, format))
    };
    if x_axis_visible && !plane.axes[0].label.is_empty() {
        let g = name(plane.axes[0].label);
        let pos = at(w - 10.0, ay - 4.0) - g.size();
        bold(painter, pos, &g, text, plane.bold);
    }
    if y_axis_visible && !plane.axes[1].label.is_empty() {
        let g = name(plane.axes[1].label);
        bold(painter, at(ax + 10.0, 5.0), &g, text, plane.bold);
    }
}

/// There is no bold face; a second copy beside the first stands for it.
fn bold(
    painter: &Painter,
    pos: Pos2,
    g: &std::sync::Arc<eframe::egui::Galley>,
    color: Color32,
    bold: bool,
) {
    painter.galley(pos, g.clone(), color);
    if bold {
        painter.galley(pos + vec2(0.6, 0.0), g.clone(), color);
    }
}

/// Every how many ticks a number fits, when the steps are the user's own.
fn label_every(spacing: f64) -> i64 {
    (40.0 / spacing).ceil().max(1.0) as i64
}

fn tick(on: bool, at: Pos2, out: Vec2, length: f32, painter: &Painter, stroke: Stroke) {
    if on {
        painter.line_segment([at, at + out * length], stroke);
    }
}

fn crisp_x(sx: f64) -> f64 {
    crisp(sx) as f64
}

fn crisp_y(sy: f64) -> f64 {
    crisp(sy) as f64
}

/// An arrow head at `tip`, pointing opposite to `back`.
fn arrow(painter: &Painter, tip: Pos2, back: Vec2, stroke: Stroke, filled: bool) {
    let n = vec2(-back.y, back.x);
    let base = tip + back * 9.0;
    if filled {
        let points = vec![tip, base + n * 4.0, base - n * 4.0];
        painter.add(Shape::convex_polygon(points, stroke.color, Stroke::NONE));
        return;
    }
    painter.line_segment([tip, base + n * 4.0], stroke);
    painter.line_segment([tip, base - n * 4.0], stroke);
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo_app_core::options::{Opt, Options};

    #[test]
    fn captions_have_the_unit_of_the_axis() {
        let pi = std::f64::consts::PI;
        let mut options = Options::default();
        assert_eq!(caption(3, 0.5, &Plane::of(&options).axes[0]), "1.5");
        assert!(Opt::XUnit.set(&mut options, "cm"));
        assert_eq!(caption(3, 2.0, &Plane::of(&options).axes[0]), "6cm");
        assert!(Opt::XUnit.set(&mut options, ""));
        assert!(Opt::XDistance.set(&mut options, "π/2"));
        let captions =
            [-2, -1, 1, 2, 3].map(|i| caption(i, pi / 2.0, &Plane::of(&options).axes[0]));
        assert_eq!(captions, ["-π", "-π/2", "π/2", "π", "3π/2"]);
        assert!(Opt::XDistance.set(&mut options, "0.75"));
        assert_eq!(caption(1, 0.75, &Plane::of(&options).axes[0]), "0.75");
    }
}
