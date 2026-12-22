//! Canvas geometry for the kernel's chart objects.

// The fills of the pie slices are translated from GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/ChartFilling.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPieChart.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/ChartStyle.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use crate::interact::ViewTransform;
use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::{RectShape, TessellationOptions, Tessellator, Vertex};
use eframe::egui::{
    pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle,
    TextureId, Vec2,
};
use geo_app_core::fill::Fill;
use geo_app_core::hatching::Pattern;
use geo_kernel::algo::charts::{ChartData, ChartMark, Pie};
use geo_kernel::kernel::appearance::{SavedTag, SavedTags};
use geo_kernel::kernel::{Construction, DrawingStyle, Id, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

mod raster;

#[derive(Default)]
struct Cache {
    generation: u64,
    entries: HashMap<Id, Entry>,
}

#[derive(PartialEq)]
struct Key {
    revision: u64,
    scale: [f64; 2],
    color: Color32,
    thickness: i32,
    /// The alpha of the slices of a pie (`ChartFilling.fill`).
    fill: u8,
    /// The line type of the rays and the rim of a pie.
    line_type: i32,
    /// The saved fill of each slice of a pie (`ChartStyle`), in slice
    /// order; empty draws the palette colours at `fill`.
    slices: Vec<Slice>,
    // TexturePaint tiles start at the view origin, even when panning.
    pattern_origin: (f64, f64),
    pixels_per_point: f32,
    options: TessellationOptions,
}

/// The saved presentation a chart is drawn with besides its colour.
#[derive(Clone, Debug)]
pub(super) struct Style {
    /// The fill opacity, from 0 to 1.
    pub opacity: f64,
    pub line_type: i32,
    /// The fill of each slice of a pie, in slice order (`ChartStyle`).
    pub slices: Vec<Slice>,
}

type Tile = (TextureId, [f64; 2]);

/// The fill of one slice of a pie (`ChartFilling.fill`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slice {
    /// `ChartStyle.getBarColor`: the colour of the slice's marks.
    pub color: Color32,
    /// What covers the slice on its own: the slice colour at its alpha,
    /// or the background under a pattern at the pattern's alpha.
    pub plain: Color32,
    /// The pattern's texture and its tile in points.
    pub pattern: Option<Tile>,
}

/// What a file saved for one bar of a chart (`ChartStyle`).
#[derive(Default)]
struct Bar {
    color: Option<Color32>,
    alpha: Option<f64>,
    fill: Option<u8>,
    distance: Option<i32>,
    angle: Option<i32>,
    symbol: Option<String>,
}

/// The fill of every slice of `pie`: the saved style of its bars
/// (`ChartStyle`) over the fill of the object itself, as
/// `ChartFilling.fill` paints them. Pictures keep their own colours,
/// while an object hatch takes the colour of the individual slice.
pub(super) fn slice_fills(
    pie: &Pie,
    opacity: f64,
    tags: Option<&SavedTags>,
    object: Option<(Pattern, super::fill::Look)>,
    background: Color32,
    mut tile: impl FnMut(&Fill) -> Option<Tile>,
) -> Vec<Slice> {
    part_fills(
        pie.slices().map(|(index, _, _)| {
            let [r, g, b] = Pie::slice_color(index);
            Color32::from_rgb(r, g, b)
        }),
        opacity,
        tags,
        object,
        background,
        &mut tile,
    )
}

pub(super) fn bar_fills(
    marks: &[ChartMark],
    color: Color32,
    opacity: f64,
    tags: Option<&SavedTags>,
    object: Option<(Pattern, super::fill::Look)>,
    background: Color32,
    mut tile: impl FnMut(&Fill) -> Option<Tile>,
) -> Vec<Slice> {
    if !marks
        .iter()
        .any(|mark| matches!(mark, ChartMark::Bar { .. }))
    {
        return Vec::new();
    }
    part_fills(
        std::iter::repeat_n(color, marks.len()),
        opacity,
        tags,
        object,
        background,
        &mut tile,
    )
}

fn part_fills(
    colors: impl Iterator<Item = Color32>,
    opacity: f64,
    tags: Option<&SavedTags>,
    object: Option<(Pattern, super::fill::Look)>,
    background: Color32,
    mut tile: impl FnMut(&Fill) -> Option<Tile>,
) -> Vec<Slice> {
    let bars = bars(tags);
    colors
        .enumerate()
        .map(|(index, default_color)| {
            let bar = bars.get(&(index + 1));
            let mut color = bar.and_then(|bar| bar.color).unwrap_or(default_color);
            let alpha = bar.and_then(|bar| bar.alpha);
            let hatch = bar
                .and_then(|bar| bar.fill)
                .and_then(Pattern::from_code)
                .filter(|pattern| pattern.is_hatch());
            let (plain, pattern) = if let Some(pattern) = hatch {
                let fill = Fill {
                    pattern,
                    // The reference clamps the angle and distance of a tile.
                    angle: bar.and_then(|bar| bar.angle).unwrap_or(-1),
                    distance: bar.and_then(|bar| bar.distance).unwrap_or(-1),
                    symbol: bar.and_then(|bar| bar.symbol.clone()),
                    inverse: false,
                    image: None,
                    image_name: None,
                };
                let paper = match alpha {
                    Some(alpha) if alpha > 0.0 => super::fill::faded(background, alpha),
                    _ => Color32::TRANSPARENT,
                };
                (paper, tile(&fill))
            } else if let Some((kind, look)) = object {
                if kind == Pattern::Image {
                    color = look.tint;
                }
                (look.plain, look.pattern)
            } else {
                let alpha = alpha.filter(|&alpha| alpha >= 0.0).unwrap_or(opacity);
                let plain = if opacity > 0.0 {
                    super::fill::faded(color, alpha)
                } else {
                    Color32::TRANSPARENT
                };
                (plain, None)
            };
            Slice {
                color,
                plain,
                pattern,
            }
        })
        .collect()
}

/// The tags of each bar of a chart, by `barNumber` (from 1), later tags
/// over earlier ones as the reader applies them.
fn bars(tags: Option<&SavedTags>) -> HashMap<usize, Bar> {
    fn walk(tag: &SavedTag, bars: &mut HashMap<usize, Bar>) {
        if tag.name == "tag" {
            let attr = |name: &str| {
                tag.attributes
                    .iter()
                    .find(|[key, _]| key == name)
                    .map(|[_, value]| value.as_str())
            };
            if let (Some(key), Some(value)) = (attr("key"), attr("value")) {
                if let Some(number) = attr("barNumber")
                    .and_then(|number| number.parse::<usize>().ok())
                    .filter(|&number| number > 0)
                {
                    let bar = bars.entry(number).or_default();
                    match key {
                        "barColor" => bar.color = slice_color(value),
                        "barAlpha" => {
                            bar.alpha = value
                                .parse::<f32>()
                                .ok()
                                .filter(|a| a.is_finite())
                                .map(f64::from)
                        }
                        "barFillType" => bar.fill = value.parse().ok(),
                        "barHatchDistance" => bar.distance = value.parse().ok(),
                        "barHatchAngle" => bar.angle = value.parse().ok(),
                        "barSymbol" => bar.symbol = Some(value.to_owned()),
                        _ => {}
                    }
                }
            }
        }
        for child in &tag.children {
            walk(child, bars);
        }
    }
    let mut bars = HashMap::new();
    let Some(tags) = tags else {
        return bars;
    };
    for tag in &tags.tags {
        walk(tag, &mut bars);
    }
    bars
}

/// The colour of a `barColor` tag, `rgba(r, g, b, a)`: the reader keeps the
/// three channels.
fn slice_color(text: &str) -> Option<Color32> {
    let fields = text.strip_prefix("rgba(")?.strip_suffix(')')?;
    let mut fields = fields.split(',');
    let mut next = || fields.next()?.trim().parse::<u8>().ok();
    Some(Color32::from_rgb(next()?, next()?, next()?))
}

struct Entry {
    key: Key,
    origin: (f64, f64),
    drawing: Drawing,
    bounds: Rect,
    label: Option<Pos2>,
}

enum Drawing {
    /// The meshes of a chart, each in its own texture (`Vec` because a
    /// hatched pie slice has the pattern's texture beside the slices').
    Meshes(Vec<Arc<Mesh>>),
    Raster(TextureHandle),
}

#[cfg(test)]
thread_local! {
    static BUILDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn builds() -> u64 {
    BUILDS.with(std::cell::Cell::get)
}

pub(super) struct Frame<'a> {
    painter: &'a Painter,
    rect: Rect,
    view: ViewTransform,
    cache: Arc<Mutex<Cache>>,
    pixels_per_point: f32,
    options: TessellationOptions,
}

impl<'a> Frame<'a> {
    pub(super) fn new(
        painter: &'a Painter,
        rect: Rect,
        c: &Construction,
        view: &ViewTransform,
        generation: u64,
    ) -> Option<Self> {
        let cache_id = crate::views::cache_id(painter.ctx(), "construction chart drawings");
        if c.charts().len() == 0 {
            if let Some(cache) = painter
                .ctx()
                .data(|data| data.get_temp::<Arc<Mutex<Cache>>>(cache_id))
            {
                cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .entries
                    .clear();
            }
            return None;
        }
        let cache = painter.ctx().data_mut(|data| {
            data.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(cache_id)
                .clone()
        });
        {
            let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
            if cache.generation != generation {
                cache.generation = generation;
                cache.entries.clear();
            }
        }
        Some(Self {
            painter,
            rect,
            view: *view,
            cache,
            pixels_per_point: painter.ctx().pixels_per_point(),
            options: painter.ctx().tessellation_options(|o| *o),
        })
    }

    pub(super) fn draw(
        &self,
        c: &Construction,
        id: Id,
        chart: &ChartData,
        color: Color32,
        style: Style,
    ) -> Option<Pos2> {
        let DrawingStyle {
            line_thickness,
            show_label,
            ..
        } = c.drawing_style(id);
        let pattern_origin = if style.slices.iter().any(|slice| slice.pattern.is_some()) {
            let origin = chart.pie.as_ref().map(|pie| pie.center).or_else(|| {
                ChartMark::bounds(&chart.marks)
                    .map(|[x, y, x1, y1]| (x.midpoint(x1), y.midpoint(y1)))
            })?;
            let (x, y) = self.view.world_to_screen(origin.0, origin.1);
            let density = f64::from(self.pixels_per_point.max(1e-6));
            let shift = |v: f32| (f64::from(v) * density).fract() / density;
            (x + shift(self.rect.min.x), y + shift(self.rect.min.y))
        } else {
            (0.0, 0.0)
        };
        let key = Key {
            pattern_origin,
            revision: chart.revision(),
            scale: [self.view.xscale(), self.view.yscale()],
            color,
            thickness: line_thickness,
            fill: (255.0 * style.opacity.clamp(0.0, 1.0)) as u8,
            line_type: style.line_type,
            slices: style.slices,
            pixels_per_point: self.pixels_per_point,
            options: self.options,
        };
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.entries.get(&id).is_none_or(|entry| entry.key != key) {
            cache.entries.insert(id, build(key, chart, self.painter));
        }

        let drawing = &cache.entries[&id];
        let (x, y) = self
            .view
            .world_to_screen(drawing.origin.0, drawing.origin.1);
        let offset = self.rect.min.to_vec2() + vec2(x as f32, y as f32);
        let bounds = drawing.bounds.translate(offset);
        if self.rect.intersects(bounds) {
            match &drawing.drawing {
                Drawing::Meshes(meshes) => {
                    for mesh in meshes.iter().filter(|mesh| !mesh.is_empty()) {
                        let idx = self.painter.add(Shape::Mesh(mesh.clone()));
                        self.painter.ctx().graphics_mut(|layers| {
                            layers
                                .entry(self.painter.layer_id())
                                .mutate_shape(idx, |shape| {
                                    shape.transform_after_tessellation =
                                        TSTransform::from_translation(offset);
                                });
                        });
                    }
                }
                Drawing::Raster(texture) => {
                    self.painter.image(
                        texture.id(),
                        bounds,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
        }
        // the outline goes over the slices (`DrawPieChart.draw` strokes
        // after it fills), or opaque slices hide the rays
        if self.rect.intersects(bounds) && super::dash::is_dashed(style.line_type) {
            if let Some(pie) = &chart.pie {
                let (cx, cy) = self.view.world_to_screen(pie.center.0, pie.center.1);
                let center = self.rect.min + vec2(cx as f32, cy as f32);
                let radius = vec2(
                    (pie.radius * self.view.xscale()) as f32,
                    (pie.radius * self.view.yscale()) as f32,
                );
                let stroke = Stroke::new(line_thickness as f32 * 0.5, color);
                pie_outline(center, radius, pie, |points, closed| {
                    super::dash::path(self.painter, points, closed, stroke, style.line_type);
                });
            }
        }
        drawing
            .label
            .map(|p| p + offset)
            .filter(|_| show_label && c.value(id) == Value::PieChart)
    }
}

fn build(key: Key, chart: &ChartData, painter: &Painter) -> Entry {
    #[cfg(test)]
    BUILDS.with(|n| n.set(n.get() + 1));

    // Only the scales affect stroke geometry and density stacks. Use a
    // chart-local origin and let the painter place and clip it on every frame.
    let [sx, sy] = key.scale;
    let stacked;
    let marks = if chart.dot_stack.is_some() {
        stacked = chart.render_marks(sx, sy).collect::<Vec<_>>();
        stacked.as_slice()
    } else {
        chart.marks.as_slice()
    };
    let world = chart
        .pie
        .as_ref()
        .map(|pie| {
            let ((x, y), r) = (pie.center, pie.radius);
            [x - r, y - r, x + r, y + r]
        })
        .or_else(|| ChartMark::bounds(marks))
        .unwrap_or([0.0; 4]);
    let origin = (world[0].midpoint(world[2]), world[1].midpoint(world[3]));
    let screen =
        |(x, y): (f64, f64)| Pos2::new(((x - origin.0) * sx) as f32, ((origin.1 - y) * sy) as f32);
    let stroke = Stroke::new(key.thickness as f32 * 0.5, key.color);
    let mut options = key.options;
    options.round_line_segments_to_pixels = false;
    options.round_rects_to_pixels = false;
    let mut tess = Tessellator::new(key.pixels_per_point, options, [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    if let Some(pie) = &chart.pie {
        let radius = vec2((pie.radius * sx) as f32, (pie.radius * sy) as f32);
        let mut meshes = Vec::new();
        let label = pie_meshes(
            &key,
            &mut tess,
            &mut meshes,
            screen(pie.center),
            radius,
            pie,
            stroke,
        );
        let meshes: Vec<Arc<Mesh>> = meshes.into_iter().map(Arc::new).collect();
        let bounds = meshes
            .iter()
            .map(|mesh| mesh.calc_bounds())
            .reduce(Rect::union)
            .unwrap_or(Rect::NOTHING);
        return Entry {
            key,
            origin,
            bounds,
            drawing: Drawing::Meshes(meshes),
            label,
        };
    }

    let radius = chart
        .dot_stack
        .as_ref()
        .map_or(4.0, |stack| stack.radius() as f32);
    let extent = Rect::from_two_pos(screen((world[0], world[1])), screen((world[2], world[3])))
        .expand(radius.max(4.0) + stroke.width + 2.0);
    let patterned = key.slices.iter().any(|look| look.pattern.is_some());
    let mut patterns: HashMap<TextureId, Mesh> = HashMap::new();
    let mut outlines = Vec::new();
    let mut raster = (marks.len() >= 256 && !patterned)
        .then(|| raster::Layer::new(extent, key.pixels_per_point, painter.ctx()))
        .flatten();
    let mut draw = |shape| {
        if let Some(layer) = &mut raster {
            layer.draw(shape);
        } else {
            tess.tessellate_shape(shape, &mut mesh);
        }
    };
    for (index, &mark) in marks.iter().enumerate() {
        let shape = match mark {
            ChartMark::Bar {
                left,
                right,
                height,
            } if height != 0.0 => {
                let rect = Rect::from_two_pos(screen((left, 0.0)), screen((right, height)));
                if !rect.is_finite() {
                    continue;
                }
                let look = key.slices.get(index);
                let mut bar_stroke = stroke;
                if let Some(look) = look {
                    bar_stroke.color = look.color;
                }
                if left >= right {
                    Shape::line_segment([screen((left, 0.0)), screen((left, height))], bar_stroke)
                } else {
                    if let Some(Slice {
                        pattern: Some((texture, size)),
                        color,
                        ..
                    }) = look
                    {
                        let uv = |p: Pos2| {
                            pos2(
                                ((f64::from(p.x) + key.pattern_origin.0) / size[0]) as f32,
                                ((f64::from(p.y) + key.pattern_origin.1) / size[1]) as f32,
                            )
                        };
                        patterns
                            .entry(*texture)
                            .or_insert_with(|| Mesh::with_texture(*texture))
                            .add_rect_with_uv(
                                rect,
                                Rect::from_min_max(uv(rect.min), uv(rect.max)),
                                *color,
                            );
                        outlines.push(Shape::rect_stroke(
                            rect,
                            0.0,
                            bar_stroke,
                            StrokeKind::Middle,
                        ));
                        bar_stroke = Stroke::NONE;
                    }
                    Shape::Rect(RectShape::new(
                        rect,
                        0.0,
                        look.map_or_else(
                            || key.color.gamma_multiply(f32::from(key.fill) / 255.0),
                            |look| look.plain,
                        ),
                        bar_stroke,
                        StrokeKind::Middle,
                    ))
                }
            }
            ChartMark::Box {
                x: [left, right],
                y: [bottom, top],
            } => {
                let rect = Rect::from_two_pos(screen((left, bottom)), screen((right, top)));
                if !rect.is_finite() {
                    continue;
                }
                Shape::rect_stroke(rect, 0.0, stroke, StrokeKind::Middle)
            }
            ChartMark::Segment(ends) => {
                let ends = ends.map(screen);
                if !ends.iter().all(|p| p.is_finite()) {
                    continue;
                }
                Shape::line_segment(ends, stroke)
            }
            ChartMark::Point { at, open } => {
                let p = screen(at);
                if !p.is_finite() {
                    continue;
                }
                if open {
                    Shape::circle_stroke(p, radius, stroke)
                } else {
                    Shape::circle_filled(p, radius, key.color)
                }
            }
            ChartMark::Cross(at) => {
                let p = screen(at);
                if p.is_finite() {
                    for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] {
                        draw(Shape::line_segment([p - d, p + d], stroke));
                    }
                }
                continue;
            }
            _ => continue,
        };
        draw(shape);
    }
    let (drawing, bounds) = if let Some(layer) = raster {
        let (texture, bounds) = layer.finish(painter.ctx());
        (Drawing::Raster(texture), bounds)
    } else {
        let mut meshes = vec![Arc::new(mesh)];
        let mut patterns: Vec<_> = patterns.into_values().collect();
        patterns.sort_unstable_by_key(|mesh| mesh.texture_id);
        meshes.extend(patterns.into_iter().map(Arc::new));
        let mut outline = Mesh::default();
        for shape in outlines {
            tess.tessellate_shape(shape, &mut outline);
        }
        if !outline.is_empty() {
            meshes.push(Arc::new(outline));
        }
        let bounds = meshes
            .iter()
            .map(|mesh| mesh.calc_bounds())
            .reduce(Rect::union)
            .unwrap_or(Rect::NOTHING);
        (Drawing::Meshes(meshes), bounds)
    };
    Entry {
        key,
        origin,
        drawing,
        bounds,
        label: None,
    }
}

/// The fill of a slice drawn without a saved style: the palette colour at the
/// chart's alpha (`ChartFilling.fill` before the per-bar styles).
fn default_slice_color(key: &Key, index: usize) -> Color32 {
    let [r, g, b] = Pie::slice_color(index);
    let alpha = f32::from(key.fill) / 255.0 * f32::from(key.color.a()) / 255.0;
    Color32::from_rgb(r, g, b).gamma_multiply(alpha)
}

fn pie_meshes(
    key: &Key,
    tess: &mut Tessellator,
    meshes: &mut Vec<Mesh>,
    center: Pos2,
    radius: Vec2,
    pie: &Pie,
    stroke: Stroke,
) -> Option<Pos2> {
    if !center.is_finite() || !radius.is_finite() || radius.min_elem() <= 0.0 {
        return None;
    }
    let at = |turn: f64| {
        let (sin, cos) = (std::f64::consts::TAU * turn).sin_cos();
        center + vec2(cos as f32 * radius.x, sin as f32 * radius.y)
    };
    // The slices' colours at their alphas, in one untextured mesh.
    let mut plain = Mesh::default();
    // The patterns over them, one mesh per texture.
    let mut patterns = Vec::new();
    let mut slots = HashMap::new();
    for (index, turn, fraction) in pie.slices().filter(|&(_, _, fraction)| fraction > 0.0) {
        let steps = (fraction * f64::from(radius.max_elem()).sqrt() * 5.0)
            .ceil()
            .clamp(1.0, 256.0) as u32;
        let points: Vec<Pos2> = (0..=steps)
            .map(|step| at(turn + fraction * f64::from(step) / f64::from(steps)))
            .collect();
        let look = key.slices.get(index);
        let (plain_color, pattern, tint) = match look {
            Some(slice) => (slice.plain, slice.pattern, slice.color),
            None => (default_slice_color(key, index), None, Color32::BLACK),
        };
        if plain_color.a() > 0 {
            let first = plain.vertices.len() as u32;
            plain.colored_vertex(center, plain_color);
            for &point in &points {
                plain.colored_vertex(point, plain_color);
            }
            for step in 1..=steps {
                plain.add_triangle(first, first + step, first + step + 1);
            }
        }
        let Some((texture, size)) = pattern else {
            continue;
        };
        let slot = *slots.entry(texture).or_insert_with(|| {
            patterns.push(Mesh::with_texture(texture));
            patterns.len() - 1
        });
        let mesh = &mut patterns[slot];
        let uv = |p: Pos2| {
            pos2(
                ((f64::from(p.x - center.x) + key.pattern_origin.0) / size[0]) as f32,
                ((f64::from(p.y - center.y) + key.pattern_origin.1) / size[1]) as f32,
            )
        };
        let first = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: center,
            uv: uv(center),
            color: tint,
        });
        for &point in &points {
            mesh.vertices.push(Vertex {
                pos: point,
                uv: uv(point),
                color: tint,
            });
        }
        for step in 1..=steps {
            mesh.add_triangle(first, first + step, first + step + 1);
        }
    }
    if !plain.is_empty() {
        meshes.push(plain);
    }
    meshes.extend(patterns);
    // a dashed outline is drawn on every frame (`Frame::draw`)
    let mut outline = Mesh::default();
    if stroke.width > 0.0 && !super::dash::is_dashed(key.line_type) {
        for (_, turn, fraction) in pie.slices() {
            let end = turn + fraction;
            if end.is_finite() {
                tess.tessellate_shape(Shape::line_segment([center, at(end)], stroke), &mut outline);
            }
        }
        tess.tessellate_shape(Shape::ellipse_stroke(center, radius, stroke), &mut outline);
    }
    if !outline.is_empty() {
        meshes.push(outline);
    }
    Some(center + radius * std::f32::consts::FRAC_1_SQRT_2)
}

/// The rays between the slices of a pie and its rim (`DrawPieChart.draw`),
/// handed to `stroke` as polylines on the screen.
fn pie_outline(center: Pos2, radius: Vec2, pie: &Pie, mut stroke: impl FnMut(Vec<Pos2>, bool)) {
    if !center.is_finite() || !radius.is_finite() || radius.min_elem() <= 0.0 {
        return;
    }
    for (_, turn, fraction) in pie.slices() {
        let end = turn + fraction;
        if end.is_finite() {
            let (sin, cos) = (std::f64::consts::TAU * end).sin_cos();
            stroke(
                vec![
                    center,
                    center + vec2(cos as f32 * radius.x, sin as f32 * radius.y),
                ],
                false,
            );
        }
    }
    stroke(super::dash::ellipse(center, radius.x, radius.y), true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{headless, view::Camera};
    use eframe::egui;

    fn key(fill: u8, slices: Vec<Slice>) -> Key {
        Key {
            pattern_origin: (0.0, 0.0),
            revision: 0,
            scale: [50.0; 2],
            color: Color32::BLACK,
            thickness: 3,
            fill,
            line_type: 0,
            slices,
            pixels_per_point: 1.0,
            options: TessellationOptions::default(),
        }
    }

    fn chart_construction(script: &str) -> Construction {
        geo_kernel::script::load(script).unwrap()
    }

    #[test]
    fn pie_uses_both_screen_radii_and_draws_its_rim_and_rays() {
        let c = chart_construction("p = PieChart({1, 1, 1, 1})");
        let pie = c.chart(c.id("p").unwrap()).unwrap().pie.as_ref().unwrap();
        let center = Pos2::new(200.0, 150.0);
        let radius = vec2(90.0, 30.0);
        let key = key(255, Vec::new());
        let bounds = |meshes: &[Mesh]| {
            meshes
                .iter()
                .map(Mesh::calc_bounds)
                .reduce(Rect::union)
                .unwrap()
        };
        let mut tess = Tessellator::new(1.0, key.options, [1, 1], Vec::new());
        let mut fill = Vec::new();
        let label = pie_meshes(
            &key,
            &mut tess,
            &mut fill,
            center,
            radius,
            pie,
            Stroke::NONE,
        );
        assert_eq!(bounds(&fill).size(), radius * 2.0);
        assert_eq!(
            label,
            Some(center + radius * std::f32::consts::FRAC_1_SQRT_2)
        );
        let mut outlined = Vec::new();
        pie_meshes(
            &key,
            &mut tess,
            &mut outlined,
            center,
            radius,
            pie,
            Stroke::new(1.5, Color32::BLACK),
        );
        let indices = |meshes: &[Mesh]| meshes.iter().map(|mesh| mesh.indices.len()).sum::<usize>();
        assert!(indices(&outlined) > indices(&fill));
        assert!(bounds(&outlined).contains_rect(bounds(&fill)));
    }

    #[test]
    fn a_dashed_pie_draws_its_rays_and_rim_over_its_slices() {
        let mut c = geo_kernel::script::load("p = PieChart({1, 1, 1, 1})").unwrap();
        let p = c.id("p").unwrap();
        let mut thick = c.drawing_style(p);
        thick.line_thickness = 4;
        c.set_drawing_style(p, thick);
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let view = Camera::STANDARD.transform(800.0, 600.0);
        let ctx = egui::Context::default();
        let input = headless::raw_input(canvas, 0.0, 1.0 / 60.0, Vec::new());
        let mut out = ctx.run_ui(input, |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            let frame = Frame::new(&painter, canvas, &c, &view, 0).unwrap();
            let id = c.id("p").unwrap();
            let style = Style {
                opacity: 1.0,
                line_type: 15,
                slices: Vec::new(),
            };
            frame.draw(&c, id, c.chart(id).unwrap(), Color32::BLUE, style);
        });
        out.textures_delta.clear();
        let kinds: Vec<bool> = out
            .shapes
            .iter()
            .map(|shape| matches!(shape.shape, Shape::Mesh(_)))
            .collect();
        let slices = kinds.iter().position(|&mesh| mesh).expect("slices");
        let first_stroke = kinds.iter().position(|&mesh| !mesh).expect("outline");
        assert!(slices < first_stroke, "{kinds:?}");
    }

    #[test]
    fn histogram_meshes_follow_a_density_change() {
        let mut c = geo_kernel::script::load(
            "scale = 2\nchart = Histogram({0, 2, 5}, {0, 1, 2, 5}, true, scale)",
        )
        .unwrap();
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let view = Camera::STANDARD.transform(800.0, 600.0);
        let ctx = egui::Context::default();
        let frame = |c: &Construction, view: &ViewTransform| {
            let input = headless::raw_input(canvas, 0.0, 1.0 / 60.0, Vec::new());
            let mut out = ctx.run_ui(input, |ui| {
                let painter = ui.ctx().layer_painter(egui::LayerId::background());
                let frame = Frame::new(&painter, canvas, c, view, 0).unwrap();
                let id = c.id("chart").unwrap();
                frame.draw(
                    c,
                    id,
                    c.chart(id).unwrap(),
                    Color32::GREEN,
                    Style {
                        opacity: 1.0,
                        line_type: 0,
                        slices: Vec::new(),
                    },
                );
            });
            out.textures_delta.clear();
            out.shapes
                .into_iter()
                .filter_map(|shape| match shape.shape {
                    Shape::Mesh(mesh) => {
                        Some(shape.transform_after_tessellation * mesh.calc_bounds())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let before = frame(&c, &view);
        let built = builds();
        assert_eq!(before, frame(&c, &view));
        assert_eq!(builds(), built);
        let mut camera = Camera::STANDARD;
        camera.pan_pixels(20.0, 10.0);
        assert_eq!(
            frame(&c, &camera.transform(800.0, 600.0)),
            [before[0].translate(vec2(20.0, 10.0))]
        );
        assert_eq!(builds(), built);
        c.set_number(c.id("scale").unwrap(), 3.0).unwrap();
        let after = frame(&c, &view);
        assert_eq!(builds(), built + 1);
        assert_eq!(before.len(), 1);
        assert_eq!(after.len(), before.len());
        for (before, after) in before.into_iter().zip(after) {
            assert_eq!(before.width(), after.width());
            assert!(before.height() < after.height());
        }
    }

    fn tag(bar: &str, key: &str, value: &str) -> SavedTag {
        SavedTag {
            name: "tag".to_owned(),
            attributes: vec![
                ["key".to_owned(), key.to_owned()],
                ["barNumber".to_owned(), bar.to_owned()],
                ["value".to_owned(), value.to_owned()],
            ],
            children: Vec::new(),
        }
    }

    fn tags(children: Vec<SavedTag>) -> SavedTags {
        SavedTags {
            class: "piechart".to_owned(),
            tags: vec![SavedTag {
                name: "tags".to_owned(),
                attributes: Vec::new(),
                children,
            }],
        }
    }

    #[test]
    fn bar_fills_take_saved_color_alpha_and_hatch_in_bar_order() {
        let c = chart_construction("b = BarChart({1, 2, 3}, {2, 4, 6})");
        let chart = c.chart(c.id("b").unwrap()).unwrap();
        let saved = tags(vec![
            tag("1", "barColor", "rgba(255, 0, 0, 1)"),
            tag("1", "barAlpha", "0.5"),
            tag("2", "barFillType", "1"),
            tag("2", "barHatchDistance", "9"),
        ]);
        let fills = bar_fills(
            &chart.marks,
            Color32::BLUE,
            0.24,
            Some(&saved),
            None,
            Color32::WHITE,
            |fill| {
                assert_eq!(fill.distance, 9);
                Some((TextureId::Managed(20), [9.0, 9.0]))
            },
        );
        assert_eq!(fills[0].color, Color32::RED);
        assert_eq!(fills[0].plain, super::super::fill::faded(Color32::RED, 0.5));
        assert_eq!(fills[1].pattern, Some((TextureId::Managed(20), [9.0, 9.0])));
        assert_eq!(
            fills[2].plain,
            super::super::fill::faded(Color32::BLUE, 0.24)
        );
    }

    #[test]
    fn pie_slices_take_their_saved_color_alpha_and_hatch() {
        let c = chart_construction("p = PieChart({1, 2, 3})");
        let pie = c.chart(c.id("p").unwrap()).unwrap().pie.as_ref().unwrap();
        let saved = tags(vec![
            tag("2", "barColor", "rgba(255,0,0,1.0)"),
            tag("2", "barAlpha", "0.5"),
            tag("2", "barFillType", "1"),
            tag("2", "barHatchDistance", "12"),
            tag("2", "barHatchAngle", "30"),
        ]);
        let texture = TextureId::User(7);
        let mut asked = Vec::new();
        let slices = slice_fills(pie, 1.0, Some(&saved), None, Color32::WHITE, |fill| {
            asked.push((fill.pattern, fill.angle, fill.distance));
            Some((texture, [12.0, 10.0]))
        });
        assert_eq!(slices.len(), 3);
        // The first slice has the palette colour at the object's opacity.
        let [r, g, b] = Pie::slice_color(0);
        assert_eq!(slices[0].color, Color32::from_rgb(r, g, b));
        assert_eq!(slices[0].plain, Color32::from_rgb(r, g, b));
        assert_eq!(slices[0].pattern, None);
        // The second takes its saved colour, alpha and hatch.
        assert_eq!(slices[1].color, Color32::from_rgb(255, 0, 0));
        assert_eq!(
            slices[1].plain,
            crate::draw::fill::faded(Color32::WHITE, 0.5)
        );
        assert_eq!(slices[1].pattern, Some((texture, [12.0, 10.0])));
        assert_eq!(asked, [(Pattern::Hatch, 30, 12)]);
        // The third has no saved style.
        let [r, g, b] = Pie::slice_color(2);
        assert_eq!(slices[2].plain, Color32::from_rgb(r, g, b));
    }

    #[test]
    fn a_pie_takes_the_hatching_of_its_object_under_a_saved_bar() {
        let c = chart_construction("p = PieChart({1, 1})");
        let pie = c.chart(c.id("p").unwrap()).unwrap().pie.as_ref().unwrap();
        let object = TextureId::User(9);
        let bar = TextureId::User(10);
        let paper = crate::draw::fill::faded(Color32::WHITE, 0.25);
        let saved = tags(vec![tag("1", "barFillType", "2")]);
        let mut asked = Vec::new();
        let slices = slice_fills(
            pie,
            0.25,
            Some(&saved),
            Some((
                Pattern::Hatch,
                crate::draw::fill::Look {
                    plain: paper,
                    tint: Color32::WHITE,
                    pattern: Some((object, [8.0, 8.0])),
                },
            )),
            Color32::WHITE,
            |fill| {
                asked.push(fill.pattern);
                Some((bar, [4.0, 4.0]))
            },
        );
        // The first slice has a saved fill of its own: it wins.
        assert_eq!(asked, [Pattern::Crosshatched]);
        assert_eq!(slices[0].pattern, Some((bar, [4.0, 4.0])));
        // The other takes the object's hatching at its opacity.
        assert_eq!(slices[1].plain, paper);
        assert_eq!(slices[1].pattern, Some((object, [8.0, 8.0])));
    }

    #[test]
    fn a_hatched_slice_draws_its_pattern_over_the_slices() {
        let c = chart_construction("p = PieChart({1, 1})");
        let pie = c.chart(c.id("p").unwrap()).unwrap().pie.as_ref().unwrap();
        let texture = TextureId::User(3);
        let mut key = key(
            255,
            vec![
                Slice {
                    color: Color32::RED,
                    plain: Color32::RED,
                    pattern: None,
                },
                Slice {
                    color: Color32::GREEN,
                    plain: Color32::TRANSPARENT,
                    pattern: Some((texture, [10.0, 10.0])),
                },
            ],
        );
        key.pattern_origin = (103.0, 107.5);
        let mut tess = Tessellator::new(1.0, key.options, [1, 1], Vec::new());
        let mut meshes = Vec::new();
        pie_meshes(
            &key,
            &mut tess,
            &mut meshes,
            Pos2::new(100.0, 100.0),
            vec2(50.0, 50.0),
            pie,
            Stroke::NONE,
        );
        assert_eq!(meshes.len(), 2);
        assert_eq!(meshes[0].texture_id, TextureId::default());
        assert!(meshes[0].vertices.iter().any(|v| v.color == Color32::RED));
        assert_eq!(meshes[1].texture_id, texture);
        assert!(meshes[1].vertices.iter().all(|v| v.color == Color32::GREEN));
        assert_eq!(meshes[1].vertices[0].uv, pos2(10.3, 10.75));
        // The tile wraps over a slice wider than it.
        assert!(meshes[1]
            .vertices
            .iter()
            .any(|v| v.uv.x > 1.0 || v.uv.y > 1.0));
    }

    #[test]
    fn pie_fill_opacity_fades_the_slices() {
        let c = chart_construction("p = PieChart({1, 1})");
        let pie = c.chart(c.id("p").unwrap()).unwrap().pie.as_ref().unwrap();
        let [r, g, b] = Pie::slice_color(0);
        let faded = slice_fills(pie, 0.4, None, None, Color32::WHITE, |_| None);
        assert_eq!(
            faded[0].plain,
            crate::draw::fill::faded(Color32::from_rgb(r, g, b), 0.4)
        );
        assert!(faded[0].plain.a() < 255);
        // At no opacity nothing is painted.
        let clear = slice_fills(pie, 0.0, None, None, Color32::WHITE, |_| None);
        assert_eq!(clear[0].plain, Color32::TRANSPARENT);
    }

    /// The shapes one frame of the window paints on an 800 by 600 canvas.
    fn painted(wb: &crate::workbench::Workbench) -> Vec<Shape> {
        let c = wb.construction();
        let view = Camera::STANDARD.transform(800.0, 600.0);
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::theme::fonts());
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            let scene = crate::draw::Scene {
                visible: &|id| wb.is_drawn(id),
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
            crate::draw::paint(ui.painter(), rect, c, &view, &scene);
        });
        out.textures_delta.clear();
        out.shapes.into_iter().map(|shape| shape.shape).collect()
    }

    #[test]
    fn picture_fill_reopens_with_untinted_pixels_and_the_edited_opacity() {
        use crate::workbench::Workbench;
        use geo_app_core::properties::Field;
        for src in ["p = PieChart({1, 2})", "p = Circle((0,0),2)"] {
            let mut wb = Workbench::from_script(src).unwrap();
            let labels = ["p".to_string()];
            let png =
                include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
            wb.set_fill_image(&labels, png.to_vec()).unwrap();
            wb.edit_property(&labels, Field::FillOpacity, "40", None)
                .unwrap();
            let mut reopened = Workbench::default();
            reopened
                .load_bytes(&wb.export_ggb(None).unwrap(), "picture.ggb")
                .unwrap();
            let tint = crate::draw::fill::faded(Color32::WHITE, 0.4);
            for doc in [&wb, &reopened] {
                assert!(
                    painted(doc)
                        .iter()
                        .any(|shape| matches!(shape, Shape::Mesh(mesh)
                    if mesh.texture_id != TextureId::default()
                        && !mesh.vertices.is_empty()
                        && mesh.vertices.iter().all(|v| v.color == tint))),
                    "{src}"
                );
            }
        }
    }

    #[test]
    fn edited_pie_symbols_cover_both_slices_after_reopening() {
        use crate::workbench::Workbench;
        use geo_app_core::properties::Field::*;
        let mut wb = Workbench::from_script("p = PieChart({1, 2})").unwrap();
        for (field, value) in [(FillType, "8"), (HatchDistance, "15"), (FillSymbol, "#")] {
            wb.edit_property(&["p".into()], field, value, None).unwrap();
        }
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "symbols.ggb")
            .unwrap();
        for chart in [&wb, &reopened] {
            let shapes = painted(chart);
            for index in 0..2 {
                let [r, g, b] = Pie::slice_color(index);
                let tint = Color32::from_rgb(r, g, b);
                assert!(
                    shapes.iter().any(|shape| matches!(shape, Shape::Mesh(mesh)
                    if mesh.texture_id != TextureId::default()
                        && mesh.vertices.iter().any(|v| v.color == tint))),
                    "slice {index}"
                );
            }
        }
    }

    #[test]
    fn a_saved_hatched_pie_slice_paints_its_pattern_in_its_bar_color() {
        let mut wb = crate::workbench::Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-property-review-001.xml"),
            "saved",
        )
        .unwrap();
        let shapes = painted(&wb);
        let meshes: Vec<&Mesh> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Mesh(mesh) => Some(&**mesh),
                _ => None,
            })
            .collect();
        let hatched: Vec<&&Mesh> = meshes
            .iter()
            .filter(|mesh| mesh.texture_id != TextureId::default())
            .collect();
        assert!(!hatched.is_empty(), "no hatching");
        let yellow = Color32::from_rgb(224, 191, 0);
        assert!(
            hatched
                .iter()
                .any(|mesh| mesh.vertices.iter().all(|v| v.color == yellow)),
            "{:?}",
            hatched
                .iter()
                .map(|mesh| mesh.vertices.first().map(|v| v.color))
                .collect::<Vec<_>>()
        );
        // The other slices keep their saved colours.
        for color in [
            Color32::from_rgb(101, 87, 210),
            Color32::from_rgb(59, 180, 166),
        ] {
            assert!(
                meshes
                    .iter()
                    .any(|mesh| mesh.vertices.iter().any(|v| v.color == color)),
                "{color:?}"
            );
        }
    }
}
