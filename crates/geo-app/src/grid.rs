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
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect};
use eframe::egui::{Shape, Stroke, TextFormat, Vec2};
use geo_app_core::app::Decor;
use geo_app_core::options::{Axis, Plane};

/// The size of the axis numbers: three quarters of the font size of the
/// document, at least 10 points (`EuclidianView.initFontCoords`).
pub(crate) fn tick_font_size(font_size: f32) -> f32 {
    (font_size * 0.75).round().max(10.0)
}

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

/// `Unicode.currencyList`.
const CURRENCIES: &str =
    "\u{3ef}$\u{20ab}\u{20ac}\u{20b9}\u{a3}\u{20a8}\u{20aa}\u{20ae}\u{20a9}\u{a5}";

/// A tick of a currency axis (`DrawAxis.tickUnit`, `formatUnitLabel`): the
/// value to the cent, the sign before the unit and the unit before the
/// number; `$` and `,` group the thousands, and `,` is not written.
fn currency_caption(value: f64, unit: &str) -> String {
    let num = (100.0 * value).round() / 100.0;
    let integer = num.fract() == 0.0;
    let text = if integer {
        format!("{}", num as i64)
    } else {
        format!("{num}")
    };
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest.to_owned()),
        None => ("", text),
    };
    let mut body = String::new();
    if matches!(unit, "$" | ",") && num.abs() >= 1000.0 {
        let mut first = digits.len() % 3;
        if first == 0 {
            first = 3;
        }
        body.push_str(&digits[..first]);
        let mut i = first;
        while i < digits.len() {
            body.push(',');
            body.push_str(&digits[i..(i + 3).min(digits.len())]);
            i += 3;
        }
    } else {
        body.push_str(&digits);
    }
    if !integer && (num * 100.0).round() % 10.0 == 0.0 {
        body.push('0');
    }
    let unit = if unit == "," { "" } else { unit };
    format!("{sign}{unit}{body}")
}

/// The caption of the tick `index * step` with the unit of the axis.
fn caption(index: i64, step: f64, axis: &Axis) -> String {
    let value = index as f64 * step;
    let unit = axis.unit.trim();
    let mut chars = unit.chars();
    if unit == "," || chars.next().is_some_and(|c| CURRENCIES.contains(c)) && chars.next().is_none()
    {
        return currency_caption(value, unit);
    }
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

/// The crossing in view pixels and the actual positions of the axes,
/// including axes that are stuck to an edge.
pub(crate) fn axis_pixels(
    t: &ViewTransform,
    plane: &Plane,
    height: f64,
    tick_font: f32,
) -> ((f64, f64), (f64, f64)) {
    let (x, y) = t.world_to_screen(plane.axes[1].cross, plane.axes[0].cross);
    let axis_x = if plane.axes[1].stick { 34.0 } else { x };
    let axis_y = if plane.axes[0].stick {
        height - f64::from(tick_font) - 8.0
    } else {
        y
    };
    ((x, y), (axis_x, axis_y))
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
    let font_size = crate::describe::font_size();
    let tick_font = tick_font_size(font_size);
    let font = theme::canvas_font(tick_font, plane.serif, plane.bold);
    let galley_of = |s: String| axis_text(painter, s, font.clone(), text, plane.italic);
    let ((ox, oy), (ax, ay)) = axis_pixels(t, plane, h, tick_font);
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

    let both_zero = crossing == [0.0, 0.0];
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
            // `DrawAxis`: the number where the axes cross is left to the
            // origin's "0" only when both cross at 0; otherwise it stands
            // 6 px right of the y axis
            let at_cross = y_axis && (x - crossing[0]).abs() < 1e-12;
            if !plane.axes[0].numbers || i % every != 0 || (at_cross && both_zero) {
                continue;
            }
            let g = galley_of(caption(i, numbering[0], &plane.axes[0]));
            let top = (ay + 4.0).clamp(2.0, (h - g.size().y as f64 - 2.0).max(2.0));
            let pos = if at_cross && y_axis_visible && !plane.axes[1].positive {
                at(sx + 6.0, top)
            } else {
                at(sx, top) - vec2(g.size().x / 2.0, 0.0)
            };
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
            // 2 px above the x axis where the axes cross
            let at_cross = x_axis && (y - crossing[1]).abs() < 1e-12;
            if !plane.axes[1].numbers || i % every != 0 || (at_cross && both_zero) {
                continue;
            }
            let g = galley_of(caption(i, numbering[1], &plane.axes[1]));
            let right = (ax - 6.0).clamp(
                g.size().x as f64 + 4.0,
                (w - 4.0).max(g.size().x as f64 + 4.0),
            );
            let pos = if at_cross && x_axis_visible && !plane.axes[0].positive {
                at(right, ay - 2.0) - vec2(g.size().x, g.size().y)
            } else {
                at(right, sy) - vec2(g.size().x, g.size().y / 2.0)
            };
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
        // the origin's "0" when both axes cross at 0 (`drawZero`)
        if both_zero && origin[0] == origin[1] {
            text_at(at(ax - 6.0, ay + 4.0), &origin[0]);
        }
    }
    // The names of the axes, at their ends.
    if x_axis_visible && !plane.axes[0].label.is_empty() {
        axis_name(
            painter,
            plane.axes[0].label,
            font_size,
            text,
            at(w - 10.0, ay - 4.0),
            Align2::RIGHT_BOTTOM,
        );
    }
    if y_axis_visible && !plane.axes[1].label.is_empty() {
        axis_name(
            painter,
            plane.axes[1].label,
            font_size,
            text,
            at(ax + 10.0, 5.0),
            Align2::LEFT_TOP,
        );
    }
}

fn axis_name(
    painter: &Painter,
    label: &str,
    font_size: f32,
    color: Color32,
    anchor: Pos2,
    align: Align2,
) {
    let shown: String = label.chars().take(256).collect();
    // EuclidianView.setAxisLabel: a name has its own style tags.
    let italic = shown
        .strip_prefix("<i>")
        .and_then(|s| s.strip_suffix("</i>"));
    let shown = italic.unwrap_or(&shown);
    let bold = shown
        .strip_prefix("<b>")
        .and_then(|s| s.strip_suffix("</b>"));
    let shown = bold.unwrap_or(shown);
    if let Some(tex) = shown
        .strip_prefix('$')
        .and_then(|label| label.trim_end().strip_suffix('$'))
    {
        let formula = crate::latex::FormulaCache::new(painter).get(
            painter,
            tex,
            font_size,
            geo_latex::Style::Text,
            geo_latex::Face {
                bold: bold.is_some(),
                italic: italic.is_some(),
                ..geo_latex::Face::default()
            },
        );
        formula.paint(painter, align.anchor_size(anchor, formula.size).min, color);
        return;
    }
    let layout = |text: &str, size| {
        axis_text(
            painter,
            text.to_owned(),
            theme::canvas_font(size, false, bold.is_some()),
            color,
            italic.is_some(),
        )
    };
    if !shown.contains('_') {
        let galley = layout(shown, font_size);
        painter.galley(align.anchor_size(anchor, galley.size()).min, galley, color);
        return;
    }
    let index_size = (font_size * 0.9).floor().max(8.0);
    let mut runs = Vec::new();
    let mut width = 0.0;
    let mut height = 0.0_f32;
    let mut add = |text: &str, depth| {
        if text.is_empty() {
            return;
        }
        let size = if depth == 0 { font_size } else { index_size };
        let dy = depth as f32 * index_size / 2.0;
        let galley = layout(text, size);
        height = height.max(galley.size().y);
        let offset = vec2(width, dy);
        width += galley.size().x;
        runs.push((offset, galley));
    };
    let mut depth = 0;
    let mut start = 0;
    let mut chars = shown.char_indices();
    while let Some((at, ch)) = chars.next() {
        if ch == '_' {
            add(&shown[start..at], depth);
            start = at + 1;
            if let Some((at, following)) = chars.next() {
                start = at + following.len_utf8();
                if following == '{' {
                    depth += 1;
                } else {
                    add(&shown[at..start], depth + 1);
                }
            }
        } else if ch == '}' && depth > 0 {
            add(&shown[start..at], depth);
            start = at + 1;
            depth -= 1;
        }
    }
    add(&shown[start..], depth);
    let pos = align.anchor_size(anchor, vec2(width, height)).min;
    for (offset, galley) in runs {
        painter.galley(pos + offset, galley, color);
    }
}

fn axis_text(
    painter: &Painter,
    text: String,
    font: FontId,
    color: Color32,
    italic: bool,
) -> std::sync::Arc<eframe::egui::Galley> {
    let mut format = TextFormat::simple(font, color);
    format.italics = italic;
    painter.layout_job(eframe::egui::text::LayoutJob::single_section(text, format))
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

    /// The text the axes of `options` paint on an 800 by 600 view of
    /// -8..8 by -6..6.
    fn axis_text_shapes(options: &Options) -> Vec<eframe::egui::epaint::TextShape> {
        use geo_kernel::svg::View;
        let t = ViewTransform::new(
            View {
                xmin: -8.0,
                ymin: -6.0,
                xmax: 8.0,
                ymax: 6.0,
            },
            800.0,
            600.0,
        );
        let ctx = eframe::egui::Context::default();
        theme::apply(&ctx);
        let plane = Plane::of(options);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let rect =
                Rect::from_min_size(eframe::egui::Pos2::ZERO, eframe::egui::vec2(800.0, 600.0));
            let decor = Decor {
                grid: false,
                axes: true,
            };
            let px = geo_app_core::metrics::Metrics::desktop().numbering_px;
            paint(ui.painter(), rect, &t, decor, &plane, px);
        });
        out.textures_delta.clear();
        out.shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                eframe::egui::Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect()
    }

    fn axis_numbers(options: &Options) -> Vec<(String, eframe::egui::Pos2)> {
        axis_text_shapes(options)
            .into_iter()
            .map(|t| (t.galley.text().to_owned(), t.pos))
            .collect()
    }

    #[test]
    fn each_axis_numbers_a_crossing_away_from_the_origin() {
        // `DrawAxis`: one "0" at the origin when both axes cross at 0
        let numbers = axis_numbers(&Options::default());
        assert_eq!(numbers.iter().filter(|(s, _)| s == "0").count(), 1);
        // the x axis at y = 1, the y axis at x = 2: each draws its number
        // of the crossing, the x axis's 6 px right of the y axis, the y
        // axis's above the x axis
        let mut options = Options::default();
        assert!(Opt::XCross.set(&mut options, "1"));
        assert!(Opt::YCross.set(&mut options, "2"));
        let numbers = axis_numbers(&options);
        let find = |text: &str| {
            numbers
                .iter()
                .filter(|(s, _)| s == text)
                .map(|&(_, p)| p)
                .collect::<Vec<_>>()
        };
        // x = 2 is at 500 px, y = 1 at 250 px
        assert!(
            find("2").iter().any(|p| (p.x - 506.0).abs() < 0.5),
            "{numbers:?}"
        );
        assert!(
            find("1").iter().any(|p| p.y < 250.0 && p.x < 500.0),
            "{numbers:?}"
        );
        assert!(find("0").len() <= 2, "{numbers:?}");
    }

    #[test]
    fn axis_names_draw_plain_indices_and_latex() {
        let mut options = Options::default();
        assert!(Opt::XNumbers.set(&mut options, "false"));
        assert!(Opt::YNumbers.set(&mut options, "false"));
        assert!(Opt::XLabel.set(&mut options, "czas_{min}"));
        assert!(Opt::YLabel.set(&mut options, r"$\frac{3}{7}$"));
        let labels = axis_numbers(&options);
        let position = |name: &str| labels.iter().find(|(text, _)| text == name).unwrap().1;
        let (base, index) = (position("czas"), position("min"));
        assert!(index.x > base.x && index.y > base.y);
        assert!(position("3").y < position("7").y);
    }

    #[test]
    fn tick_numbers_and_axis_names_use_their_own_font_styles() {
        let mut options = Options::default();
        assert!(Opt::LabelSerif.set(&mut options, "true"));
        assert!(Opt::LabelBold.set(&mut options, "true"));
        assert!(Opt::LabelItalic.set(&mut options, "true"));
        assert!(Opt::XLabel.set(&mut options, "czas"));
        assert!(Opt::YLabel.set(&mut options, "<b>wysokość</b>"));
        let shapes = axis_text_shapes(&options);
        let format = |text| {
            let shape = shapes.iter().find(|t| t.galley.text() == text).unwrap();
            &shape.galley.job.sections[0].format
        };
        use eframe::egui::FontFamily;
        assert_eq!(
            format("0").font_id.family,
            FontFamily::Name("DejaVu Serif Bold".into())
        );
        assert!(format("0").italics);
        assert_eq!(format("czas").font_id.family, FontFamily::Proportional);
        assert!(!format("czas").italics);
        assert_eq!(
            format("wysokość").font_id.family,
            FontFamily::Name("DejaVu Sans Bold".into())
        );
    }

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
        // a currency goes before the number (`DrawAxis.formatUnitLabel`)
        let mut options = Options::default();
        assert!(Opt::XUnit.set(&mut options, "€"));
        assert_eq!(caption(-3, 0.5, &Plane::of(&options).axes[0]), "-€1.50");
        assert!(Opt::XUnit.set(&mut options, "$"));
        assert_eq!(caption(5, 1000.0, &Plane::of(&options).axes[0]), "$5,000");
        assert_eq!(caption(4, 0.25, &Plane::of(&options).axes[0]), "$1");
        assert!(Opt::XUnit.set(&mut options, ","));
        assert_eq!(caption(3, 10000.0, &Plane::of(&options).axes[0]), "30,000");
    }
}
