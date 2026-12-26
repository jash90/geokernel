//! Canvas geometry for the kernel's chart objects.

// The fills and outlines of the charts are translated from GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/ChartFilling.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawBarGraph.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawBoxPlot.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawPieChart.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawUpperLowerSum.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/ChartStyle.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::fill::{eight_bit, faded, Look};
use super::hatch::{Full, Hatch};
use crate::interact::ViewTransform;
use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::{TessellationOptions, Tessellator, Vertex};
use eframe::egui::{
    pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle,
    TextureId, Vec2,
};
use geo_app_core::chart_parts::{Part, Parts};
use geo_app_core::hatching::Pattern;
use geo_kernel::algo::charts::{ChartData, ChartMark, Pie};
use geo_kernel::kernel::image::RasterAsset;
use geo_kernel::kernel::{Construction, DrawingStyle, Id, Kind, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[cfg(test)]
pub(crate) mod pixel_tests;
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
    /// The colour of the outlines (`Style::stroke`).
    stroke: Color32,
    thickness: i32,
    /// The radius of the points.
    point: f32,
    /// The alpha of the slices of a pie (`ChartFilling.fill`).
    fill: u8,
    /// The line type of the rays and the rim of a pie.
    line_type: i32,
    /// The look of each part (`Style::slices`).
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
    /// The radius of the points of a list; a stick and a step graph have
    /// their own.
    pub point: f32,
    /// The colour of the outlines, but for a part with a colour of its own.
    pub stroke: Color32,
    /// The look of each part (`ChartStyle`) in their order, and of the bars
    /// of a histogram together. Empty when neither a part nor the fill of
    /// the object asks for more than a colour.
    pub slices: Vec<Slice>,
}

type Tile = (TextureId, [f64; 2]);

/// How one part of a chart is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slice {
    /// The colour the texture is multiplied with: the colour of the part
    /// for a hatch, white at the opacity of the fill for a picture.
    pub tint: Color32,
    /// The outline of a bar, stick or step.
    pub outline: Color32,
    /// What covers the part on its own: its colour at its alpha, or the
    /// background under a pattern.
    pub plain: Color32,
    /// The pattern's texture and its tile in points.
    pub pattern: Option<Tile>,
}

/// What the parts of a chart take from the chart itself.
pub(super) struct Parent {
    pub color: Color32,
    pub opacity: f64,
    /// The hatch or picture the whole chart is filled with.
    pub fill: Option<(Pattern, Look)>,
    pub background: Option<[u8; 4]>,
    /// In a PDF file, the opacity of the colour that is set before the first
    /// bar or before every slice.
    pub pdf: Option<f64>,
}

/// The look of every part of `chart`: the style of the part (`ChartStyle`)
/// over the one of the chart. `outline` gives a colour the line opacity of
/// the chart, `tile` makes the pattern of a hatch, and `picture` the look of
/// a part filled with a picture at an alpha.
pub(super) fn looks(
    chart: &ChartData,
    parts: &Parts<'_>,
    parent: &Parent,
    outline: impl Fn(Color32) -> Color32,
    mut tile: impl FnMut(Hatch<'_>) -> Result<Option<Tile>, Full>,
    mut picture: impl FnMut(&Arc<RasterAsset>, f64) -> Look,
) -> Vec<Slice> {
    let bars = matches!(chart.marks.first(), Some(ChartMark::Bar { .. }));
    let count = match &chart.pie {
        Some(pie) => pie.fractions.len(),
        None => chart.parts().max(usize::from(bars)),
    };
    let mut last = parent.pdf;
    let look = |part| {
        if chart.pie.is_some() {
            last = parent.pdf;
        }
        let style = parts.get(part).map(|part| part.style);
        let own = style
            .and_then(|style| style.color)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b));
        let color = own.unwrap_or_else(|| match chart.pie {
            Some(_) => {
                let [r, g, b] = Pie::slice_color(part - 1);
                Color32::from_rgb(r, g, b)
            }
            None => parent.color,
        });
        let look = if bars || chart.pie.is_some() {
            let part = parts.get(part);
            fill(part, color, parent, &mut last, &mut tile, &mut picture)
        } else {
            // the path of a stick or a step has no interior
            Look::plain(color, 0.0)
        };
        Slice {
            tint: look.tint,
            plain: look.plain,
            pattern: look.pattern,
            // `DrawBarGraph.draw` leaves the colour of the object opaque
            outline: own.map_or(parent.color, &outline),
        }
    };
    (1..=count).map(look).collect()
}

/// The fill of one part (`ChartFilling.fill`). In a PDF file `last` is the
/// opacity of the colour that was set last, at which the reference paints a
/// texture.
fn fill(
    part: Option<Part<'_>>,
    color: Color32,
    parent: &Parent,
    last: &mut Option<f64>,
    tile: &mut impl FnMut(Hatch<'_>) -> Result<Option<Tile>, Full>,
    picture: &mut impl FnMut(&Arc<RasterAsset>, f64) -> Look,
) -> Look {
    let style = part.map(|part| part.style);
    let alpha = style.and_then(|style| style.alpha);
    let pattern = style
        .and_then(|style| style.fill)
        .and_then(Pattern::from_code);
    let paper = parent
        .background
        .filter(|&rgba| rgba != [0; 4])
        .map_or(Color32::WHITE, |[r, g, b, _]| Color32::from_rgb(r, g, b));
    if let Some(pattern) = pattern.filter(|pattern| pattern.is_hatch()) {
        let tile = tile(Hatch {
            pattern,
            // The reference clamps the angle and distance of a tile.
            angle: style.and_then(|style| style.angle).unwrap_or(-1),
            distance: style.and_then(|style| style.distance).unwrap_or(-1),
            symbol: style.and_then(|style| style.symbol.as_deref()),
        });
        // Without room for its pattern a part looks as if it had none.
        if let Ok(pattern) = tile {
            let alpha = alpha.unwrap_or(0.0);
            return match *last {
                Some(last) => Look::in_pdf((paper, alpha), color, pattern, last),
                None => Look {
                    plain: faded(paper, eight_bit(alpha)),
                    tint: color,
                    pattern,
                },
            };
        }
    }
    let image = part
        .and_then(|part| part.image)
        .filter(|_| pattern == Some(Pattern::Image));
    let look = match (image, &parent.fill) {
        // `HatchingHandler.setTexture` takes the colour of the object for an
        // SVG picture. It gets the alpha of the part as it is, and a part
        // without one has -1, at which only the background shows.
        (Some(image), _) if image.is_svg() => Look::plain(parent.color, parent.opacity),
        (Some(image), _) => picture(image, alpha.unwrap_or(-1.0)),
        // a picture keeps its own colours
        (None, Some((Pattern::Image, look))) => *look,
        (None, Some((_, look))) => {
            return match *last {
                Some(last) if look.pattern.is_some() => {
                    Look::in_pdf((paper, parent.opacity), color, look.pattern, last)
                }
                _ => Look {
                    tint: color,
                    ..*look
                },
            }
        }
        (None, None) if parent.opacity > 0.0 => {
            let alpha = alpha.filter(|&alpha| alpha >= 0.0);
            Look::plain(color, alpha.unwrap_or(parent.opacity))
        }
        // nothing is painted, and no colour is set
        (None, None) => return Look::plain(color, 0.0),
    };
    if let Some(last) = last {
        *last = f64::from(look.plain.a()) / 255.0;
    }
    look
}

/// From this many marks on the bars and the sticks keep full lines, and a
/// small chart is painted into a texture.
const DENSE_MARKS: usize = 256;

impl Key {
    /// Whether the paths of `chart` are stroked with gaps in every frame. A
    /// histogram is one path, however many bars it has.
    fn is_dashed(&self, chart: &ChartData) -> bool {
        super::dash::is_dashed(self.line_type)
            && chart.pie.is_none()
            && (chart.parts() == 0 || chart.marks.len() < DENSE_MARKS)
    }
}

struct Entry {
    key: Key,
    origin: (f64, f64),
    drawing: Drawing,
    bounds: Rect,
    /// The points of a chart whose dashes go under them.
    points: Option<Arc<Mesh>>,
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
        let mut options = painter.ctx().tessellation_options(|o| *o);
        // a soft edge takes half a pixel from a shape that is saved as a path
        options.feathering &= !super::VECTOR.get();
        Some(Self {
            painter,
            rect,
            view: *view,
            cache,
            pixels_per_point: painter.ctx().pixels_per_point(),
            options,
        })
    }

    pub(super) fn draw(
        &self,
        c: &Construction,
        id: Id,
        chart: &ChartData,
        color: Color32,
        style: Style,
    ) -> Option<(f64, f64)> {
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
            point: match (&chart.dot_stack, chart.parts()) {
                (Some(stack), _) => stack.radius() as f32,
                (None, 0) => style.point,
                // `DrawBarGraph.update`
                _ => (2 + (line_thickness + 1) / 3) as f32,
            },
            revision: chart.revision(),
            scale: [self.view.xscale(), self.view.yscale()],
            color,
            stroke: style.stroke,
            thickness: line_thickness,
            fill: (255.0 * style.opacity.clamp(0.0, 1.0)) as u8,
            line_type: style.line_type,
            slices: style.slices,
            pixels_per_point: self.pixels_per_point,
            options: self.options,
        };
        let line_type = key.line_type;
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
        let paint = |mesh: &Arc<Mesh>| {
            let idx = self.painter.add(Shape::Mesh(mesh.clone()));
            self.painter.ctx().graphics_mut(|layers| {
                layers
                    .entry(self.painter.layer_id())
                    .mutate_shape(idx, |shape| {
                        shape.transform_after_tessellation = TSTransform::from_translation(offset);
                    });
            });
        };
        if self.rect.intersects(bounds) {
            match &drawing.drawing {
                Drawing::Meshes(meshes) => {
                    meshes
                        .iter()
                        .filter(|mesh| !mesh.is_empty())
                        .for_each(paint);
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
        if self.rect.intersects(bounds) && super::dash::is_dashed(line_type) {
            if let Some(pie) = &chart.pie {
                let (cx, cy) = self.view.world_to_screen(pie.center.0, pie.center.1);
                let center = self.rect.min + vec2(cx as f32, cy as f32);
                let radius = vec2(
                    (pie.radius * self.view.xscale()) as f32,
                    (pie.radius * self.view.yscale()) as f32,
                );
                let stroke = Stroke::new(line_thickness as f32 * 0.5, style.stroke);
                pie_outline(center, radius, pie, |points, closed| {
                    super::dash::path(self.painter, points, closed, stroke, line_type);
                });
            } else if drawing.key.is_dashed(chart) {
                let origin = self.rect.min.to_vec2();
                let at = |(x, y): (f64, f64)| {
                    let (x, y) = self.view.world_to_screen(x, y);
                    pos2(x as f32, y as f32) + origin
                };
                for (part, points) in outlines(c, id, chart, at) {
                    let look = part.and_then(|part| drawing.key.slices.get(part - 1));
                    let color = look.map_or(style.stroke, |look| look.outline);
                    let stroke = Stroke::new(line_thickness as f32 * 0.5, color);
                    super::dash::path(self.painter, points, false, stroke, line_type);
                }
            }
            drawing.points.iter().for_each(paint);
        }
        if !show_label {
            return None;
        }
        let font = f64::from(super::label_font());
        if c.value(id) == Value::PieChart {
            let at = drawing.label? + vec2(x as f32, y as f32);
            return Some((f64::from(at.x.trunc()), f64::from(at.y.trunc()) + font));
        }
        if !self.meets(chart) {
            return None;
        }
        let (x, y) = label_point(c, id, chart, &self.view)?;
        Some((x, y.trunc() - font))
    }

    /// Whether a path of `chart` meets the view, which the reference asks
    /// before it paints the label. Every path runs along the axes, so its
    /// box tells; one bar without a height is no path, but it is a part of
    /// the one path of a histogram.
    fn meets(&self, chart: &ChartData) -> bool {
        let (w, h) = (f64::from(self.rect.width()), f64::from(self.rect.height()));
        chart.marks.iter().any(|mark| {
            let ends = match *mark {
                ChartMark::Bar { height, .. } if height == 0.0 && chart.parts() > 0 => {
                    return false
                }
                ChartMark::Bar {
                    left,
                    right,
                    height,
                } => [(left, 0.0), (right, height)],
                ChartMark::Box {
                    x: [left, right],
                    y: [bottom, top],
                } => [(left, bottom), (right, top)],
                ChartMark::Segment(ends) => ends,
                ChartMark::Cross(at) => [at, at],
                _ => return false,
            };
            let [a, b] = ends.map(|(x, y)| self.view.world_to_screen(x, y));
            a.0.min(b.0) < w && a.0.max(b.0) > 0.0 && a.1.min(b.1) < h && a.1.max(b.1) > 0.0
        })
    }
}

/// The point on the screen whose label a chart without a pie shows, `None`
/// for one that has no label of its own.
fn label_point(
    c: &Construction,
    id: Id,
    chart: &ChartData,
    view: &ViewTransform,
) -> Option<(f64, f64)> {
    let geo_kernel::Def::Chart(def) = c.def(id) else {
        return None;
    };
    if c.kind(id) != Kind::Number {
        return None;
    }
    let mut marks = chart.marks.iter().rev();
    let end = if def.is_box_plot() {
        // `DrawBoxPlot.update`: the lower end of the median
        let &ChartMark::Segment([low, _]) = marks.nth(1)? else {
            return None;
        };
        low
    } else if def.has_bar_style() {
        // `DrawBarGraph.update`: where the last path ends
        marks.find_map(|mark| match *mark {
            ChartMark::Bar { left, height, .. } if height.abs() > 1e-8 => Some((left, 0.0)),
            ChartMark::Segment([_, end]) => Some(end),
            _ => None,
        })?
    } else {
        // `DrawUpperLowerSum.updateBarChart`: the middle of its borders
        let (&ChartMark::Bar { left, .. }, &ChartMark::Bar { right, .. }) =
            (chart.marks.first()?, chart.marks.last()?)
        else {
            return None;
        };
        let pixel = |x| (view.world_to_screen(x, 0.0).0 + 0.5).floor() as i64;
        let middle = (pixel(left) + pixel(right)) / 2 - 6;
        return Some((middle as f64, view.world_to_screen(0.0, 0.0).1));
    };
    let (x, y) = view.world_to_screen(end.0, end.1);
    Some((x.trunc(), y))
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
    let stroke = Stroke::new(key.thickness as f32 * 0.5, key.stroke);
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
        // also of a pie whose dashed outline is all it shows
        let bounds = Rect::from_center_size(screen(pie.center), radius * 2.0).expand(stroke.width);
        return Entry {
            key,
            origin,
            bounds,
            drawing: Drawing::Meshes(meshes),
            points: None,
            label,
        };
    }

    let radius = key.point;
    let dashed = key.is_dashed(chart);
    let extent = Rect::from_two_pos(screen((world[0], world[1])), screen((world[2], world[3])))
        .expand(radius.max(4.0) + stroke.width + 2.0);
    let patterned = key.slices.iter().any(|look| look.pattern.is_some());
    let mut patterns: HashMap<TextureId, Mesh> = HashMap::new();
    // `DrawBarGraph.draw` strokes when all bars are filled. The bars of a
    // histogram are one path, which paints an edge that two of them share once.
    let mut outlines = Vec::new();
    let mut before = None;
    let mut raster = (marks.len() >= DENSE_MARKS && !patterned)
        .then(|| raster::Layer::new(extent, key.pixels_per_point, painter.ctx()))
        .flatten();
    let dense = raster.is_some();
    let mut meshes = Vec::new();
    // `DrawBarGraph.draw` fills bar after bar, so a later one covers an earlier.
    let overlapping = patterned && bars_overlap(marks, sx);
    // from the leftmost to the rightmost bar in the meshes that are still open
    const NONE: (f64, f64) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut open_bars = NONE;
    let mut draw = |mesh: &mut Mesh, shape| {
        if let Some(layer) = &mut raster {
            layer.draw(shape);
        } else {
            tess.tessellate_shape(shape, mesh);
        }
    };
    // `DrawBarGraph.draw` paints the points when all paths are drawn.
    let (points, paths): (Vec<_>, Vec<_>) = marks
        .iter()
        .enumerate()
        .partition(|(_, mark)| matches!(mark, ChartMark::Point { .. }));
    let mut dots = Mesh::default();
    for (index, &mark) in paths.into_iter().chain(points) {
        let part = chart.part_of(index);
        let look = match mark {
            ChartMark::Point { .. } => None,
            _ => key.slices.get(part.map_or(0, |part| part - 1)),
        };
        let mut stroke = stroke;
        if let (Some(look), Some(_)) = (look, part) {
            stroke.color = look.outline;
        }
        if dashed {
            stroke = Stroke::NONE;
        }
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
                if left >= right {
                    outlines.push(Shape::line_segment(
                        [screen((left, 0.0)), screen((left, height))],
                        stroke,
                    ));
                    continue;
                }
                let shared = right.min(open_bars.1) - left.max(open_bars.0);
                if overlapping && shared * sx > SHARED_EDGE {
                    close(&mut meshes, &mut mesh, &mut patterns);
                    open_bars = NONE;
                }
                open_bars = (left.min(open_bars.0), right.max(open_bars.1));
                let edge = before
                    .replace((right, height))
                    .filter(|&(x, y)| part.is_none() && !dense && x == left && y * height > 0.0)
                    .map(|(x, y)| screen((x, y)).y);
                outlines.push(match edge {
                    Some(edge) => {
                        let [at, end] = [(left, 0.0), (right, height)].map(screen);
                        beside(edge, at, end, stroke)
                    }
                    None => Shape::rect_stroke(rect, 0.0, stroke, StrokeKind::Middle),
                });
                if let Some(Slice {
                    pattern: Some((texture, size)),
                    tint,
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
                            *tint,
                        );
                }
                let plain = || key.color.gamma_multiply(f32::from(key.fill) / 255.0);
                Shape::rect_filled(rect, 0.0, look.map_or_else(plain, |look| look.plain))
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
                // `DrawPoint.draw`: a dot has a black rim
                let mesh = if dashed { &mut dots } else { &mut mesh };
                let rim = if open {
                    Stroke::new(radius * 0.5, key.color)
                } else {
                    draw(mesh, Shape::circle_filled(p, radius, key.color));
                    Stroke::new(1.0, Color32::BLACK)
                };
                // the tessellator strokes a circle outside of its radius
                let inset = if dense { 0.0 } else { rim.width / 2.0 };
                draw(mesh, Shape::circle_stroke(p, radius - inset, rim));
                continue;
            }
            ChartMark::Cross(at) => {
                let p = screen(at);
                if p.is_finite() {
                    for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] {
                        draw(&mut mesh, Shape::line_segment([p - d, p + d], stroke));
                    }
                }
                continue;
            }
            _ => continue,
        };
        draw(&mut mesh, shape);
    }
    let (drawing, bounds) = if let Some(mut layer) = raster {
        if chart.parts() == 0 {
            layer.stroke_together(&outlines, stroke);
        } else {
            outlines.into_iter().for_each(|shape| layer.draw(shape));
        }
        let (texture, bounds) = layer.finish(painter.ctx());
        (Drawing::Raster(texture), bounds)
    } else {
        close(&mut meshes, &mut mesh, &mut patterns);
        for shape in outlines {
            tess.tessellate_shape(shape, &mut mesh);
        }
        meshes.push(Arc::new(mesh));
        let bounds = if dashed {
            extent
        } else {
            meshes
                .iter()
                .map(|mesh| mesh.calc_bounds())
                .reduce(Rect::union)
                .unwrap_or(Rect::NOTHING)
        };
        (Drawing::Meshes(meshes), bounds)
    };
    Entry {
        key,
        origin,
        drawing,
        bounds,
        points: dashed.then(|| Arc::new(dots)),
        label: None,
    }
}

/// The paths of the bars, sticks and boxes of a chart, each with its part,
/// in the order of their corners, in which the gaps of a line type follow.
fn outlines(
    c: &Construction,
    id: Id,
    chart: &ChartData,
    at: impl Fn((f64, f64)) -> Pos2,
) -> Vec<(Option<usize>, Vec<Pos2>)> {
    let on_screen = |corners: &[(f64, f64)]| corners.iter().map(|&p| at(p)).collect::<Vec<_>>();
    if matches!(c.def(id), geo_kernel::Def::Chart(def) if def.is_box_plot()) {
        // `DrawBoxPlot.update`
        let [outliers @ .., ChartMark::Box {
            x: [q1, q3],
            y: [bottom, top],
        }, ChartMark::Segment([min, (_, middle)]), ChartMark::Segment(whisker), ChartMark::Segment(first), ChartMark::Segment([low, high]), ChartMark::Segment([last_low, last_high])] =
            chart.marks.as_slice()
        else {
            return Vec::new();
        };
        let around = [
            *min,
            (*q1, *middle),
            (*q1, *top),
            (*q3, *top),
            (*q3, *bottom),
            (*q1, *bottom),
            (*q1, *middle),
        ];
        let lines = [first, whisker, &[*last_high, *last_low], &[*high, *low]];
        let crosses = outliers.iter().flat_map(|mark| {
            let p = match *mark {
                ChartMark::Cross(p) => at(p),
                _ => Pos2::new(f32::NAN, f32::NAN),
            };
            [vec2(4.0, 4.0), vec2(4.0, -4.0)].map(|d| vec![p - d, p + d])
        });
        return std::iter::once(on_screen(&around))
            .chain(lines.map(|line| on_screen(line)))
            .chain(crosses)
            .map(|path| (None, path))
            .collect();
    }
    let mut paths: Vec<(Option<usize>, Vec<Pos2>)> = Vec::new();
    if chart.parts() == 0 {
        // `DrawUpperLowerSum.updateBarChart`: the bars are one path
        let mut corners = Vec::new();
        for mark in &chart.marks {
            if let ChartMark::Bar {
                left,
                right,
                height,
            } = *mark
            {
                if corners.is_empty() {
                    corners.push((left, 0.0));
                }
                corners.extend([(left, height), (right, height), (right, 0.0)]);
            }
        }
        corners.extend(corners.first().copied());
        return vec![(None, on_screen(&corners))];
    }
    for (index, mark) in chart.marks.iter().enumerate() {
        let part = chart.part_of(index);
        match *mark {
            ChartMark::Bar {
                left,
                right,
                height,
            } if height != 0.0 => {
                let [start, end] = [(left, 0.0), (right, 0.0)];
                let corners = [start, (left, height), (right, height), end, start];
                paths.push((part, on_screen(&corners)));
            }
            ChartMark::Segment(ends) => {
                let [start, end] = ends.map(&at);
                match paths.last_mut() {
                    // the riser of a step
                    Some((of, path)) if *of == part && path.last() == Some(&start) => {
                        path.push(end);
                    }
                    _ => paths.push((part, vec![start, end])),
                }
            }
            _ => {}
        }
    }
    paths
}

/// The edge two bars share can differ by rounding, in pixels.
const SHARED_EDGE: f64 = 0.01;

/// Whether two bars share more than an edge, at `sx` pixels per unit.
fn bars_overlap(marks: &[ChartMark], sx: f64) -> bool {
    let mut bars: Vec<_> = marks
        .iter()
        .filter_map(|mark| match *mark {
            ChartMark::Bar { left, right, .. } => Some((left, right)),
            _ => None,
        })
        .collect();
    bars.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    bars.windows(2)
        .any(|pair| (pair[0].1 - pair[1].0) * sx > SHARED_EDGE)
}

/// Ends the mesh of the plain fills and those of the patterns over them, if
/// there are patterns: what follows covers both.
fn close(meshes: &mut Vec<Arc<Mesh>>, plain: &mut Mesh, patterns: &mut HashMap<TextureId, Mesh>) {
    if patterns.is_empty() {
        return;
    }
    meshes.push(Arc::new(std::mem::take(plain)));
    let from = meshes.len();
    meshes.extend(patterns.drain().map(|(_, mesh)| Arc::new(mesh)));
    meshes[from..].sort_unstable_by_key(|mesh| mesh.texture_id);
}

/// The outline of the bar of a histogram from `at` on the axis to `end`,
/// without the edge it shares with the bar before it, which ends at `edge`.
fn beside(edge: f32, at: Pos2, end: Pos2, stroke: Stroke) -> Shape {
    let half = stroke.width * 0.5;
    let start = if (edge - at.y).abs() < (end.y - at.y).abs() {
        let edge = edge + half.copysign(end.y - at.y);
        vec![pos2(at.x, edge), pos2(at.x, end.y)]
    } else {
        vec![pos2(at.x + half, end.y)]
    };
    let rest = [end, pos2(end.x, at.y), pos2(at.x + half, at.y)];
    Shape::line([start.as_slice(), &rest].concat(), stroke)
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
            Some(slice) => (slice.plain, slice.pattern, slice.tint),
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
        // egui strokes outside of an ellipse, the reference on both sides of it
        let radius = (radius - Vec2::splat(stroke.width * 0.5)).max(Vec2::ZERO);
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
    use geo_kernel::kernel::appearance::{SavedTag, SavedTags};

    fn key(fill: u8, slices: Vec<Slice>) -> Key {
        Key {
            pattern_origin: (0.0, 0.0),
            revision: 0,
            scale: [50.0; 2],
            color: Color32::BLACK,
            stroke: Color32::BLACK,
            thickness: 3,
            fill,
            line_type: 0,
            point: 4.0,
            slices,
            pixels_per_point: 1.0,
            options: TessellationOptions::default(),
        }
    }

    fn fills(
        chart: &ChartData,
        color: Color32,
        opacity: f64,
        parts: &Parts<'_>,
        fill: Option<(Pattern, Look)>,
        tile: impl FnMut(Hatch<'_>) -> Result<Option<Tile>, Full>,
    ) -> Vec<Slice> {
        let parent = Parent {
            color,
            opacity,
            fill,
            background: None,
            pdf: None,
        };
        let picture = |_: &Arc<RasterAsset>, _| panic!("a part has a picture");
        looks(chart, parts, &parent, |color| color, tile, picture)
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
                point: 4.0,
                stroke: Color32::BLUE,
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

    /// The left edges of the bars in every mesh that repeats the hatch all bars
    /// of `script` have, in units of the view.
    fn hatched_meshes(script: &str) -> Vec<Vec<f64>> {
        let c = chart_construction(script);
        let id = c.id("bars").unwrap();
        let chart = c.chart(id).unwrap();
        let texture = TextureId::User(3);
        let slice = || Slice {
            tint: Color32::RED,
            outline: Color32::RED,
            plain: Color32::TRANSPARENT,
            pattern: Some((texture, [10.0, 10.0])),
        };
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let view = Camera::STANDARD.transform(800.0, 600.0);
        let mut out = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            let style = Style {
                opacity: 1.0,
                line_type: 0,
                point: 4.0,
                stroke: Color32::RED,
                slices: (0..chart.parts()).map(|_| slice()).collect(),
            };
            let frame = Frame::new(ui.painter(), canvas, &c, &view, 0).unwrap();
            frame.draw(&c, id, chart, Color32::RED, style);
        });
        out.textures_delta.clear();
        let bars = |shape: &egui::epaint::ClippedShape| match &shape.shape {
            Shape::Mesh(mesh) if mesh.texture_id == texture => {
                let rects = mesh.vertices.as_chunks::<4>().0.iter();
                let left = |rect: &[egui::epaint::Vertex; 4]| {
                    let corner = shape.transform_after_tessellation * rect[0].pos;
                    let (x, _) = view.screen_to_world(corner.x.into(), corner.y.into());
                    (x * 100.0).round() / 100.0
                };
                Some(rects.map(left).collect())
            }
            _ => None,
        };
        out.shapes.iter().filter_map(bars).collect()
    }

    #[test]
    fn hatched_bars_share_a_mesh_until_one_covers_another() {
        // in no order, and 0.45 + 0.1 and 0.6 - 0.05 are not the same number
        let apart =
            "bars = BarChart({0.6, 0, 0.1, 0.2, 0.3, 0.4, 0.5}, {1, 1, 1, 1, 1, 1, 1}, 0.1)";
        assert_eq!(hatched_meshes(apart).len(), 1);
        let covered = "bars = BarChart({1, 2, 3, 4, 4.5, 6, 7}, {1, 1, 1, 1, 1, 1, 1}, 1)";
        assert_eq!(
            hatched_meshes(covered),
            [vec![0.5, 1.5, 2.5, 3.5], vec![4.0, 5.5, 6.5]]
        );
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
                        point: 4.0,
                        stroke: Color32::GREEN,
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

    /// Gives the chart `label` the tags a snapshot kept.
    fn set_tags(c: &mut Construction, label: &str, children: Vec<SavedTag>) -> Id {
        let id = c.id(label).unwrap();
        let mut style = c.appearance(id).clone();
        let pie = c.chart(id).unwrap().pie.is_some();
        let class = if pie { "piechart" } else { "numeric" };
        style.saved_tags = Some(SavedTags {
            class: class.to_owned(),
            tags: vec![SavedTag {
                name: "tags".to_owned(),
                attributes: Vec::new(),
                children,
            }],
        });
        c.set_appearance(id, style).unwrap();
        id
    }

    #[test]
    fn bar_fills_take_saved_color_alpha_and_hatch_in_bar_order() {
        let mut c = chart_construction("b = BarChart({1, 2, 3}, {2, 4, 6})");
        let saved = vec![
            tag("1", "barColor", "rgba(255, 0, 0, 1)"),
            tag("1", "barAlpha", "0.5"),
            tag("2", "barFillType", "1"),
            tag("2", "barHatchDistance", "9"),
        ];
        let id = set_tags(&mut c, "b", saved);
        let fills = fills(
            c.chart(id).unwrap(),
            Color32::BLUE,
            0.24,
            &Parts::of(&c, None, id),
            None,
            |fill| {
                assert_eq!(fill.distance, 9);
                Ok(Some((TextureId::Managed(20), [9.0, 9.0])))
            },
        );
        assert_eq!(fills[0].outline, Color32::RED);
        assert_eq!(fills[0].plain, faded(Color32::RED, 127.0 / 255.0));
        assert_eq!(fills[1].pattern, Some((TextureId::Managed(20), [9.0, 9.0])));
        assert_eq!(
            fills[2].plain,
            super::super::fill::faded(Color32::BLUE, 0.24)
        );
    }

    #[test]
    fn pie_slices_take_their_saved_color_alpha_and_hatch() {
        let mut c = chart_construction("p = PieChart({1, 2, 3})");
        let saved = vec![
            tag("2", "barColor", "rgba(255,0,0,1.0)"),
            tag("2", "barAlpha", "0.5"),
            tag("2", "barFillType", "1"),
            tag("2", "barHatchDistance", "12"),
            tag("2", "barHatchAngle", "30"),
        ];
        let id = set_tags(&mut c, "p", saved);
        let chart = c.chart(id).unwrap();
        let parts = Parts::of(&c, None, id);
        let texture = TextureId::User(7);
        let mut asked = Vec::new();
        let slices = fills(chart, Color32::BLUE, 1.0, &parts, None, |fill| {
            asked.push((fill.pattern, fill.angle, fill.distance));
            Ok(Some((texture, [12.0, 10.0])))
        });
        assert_eq!(slices.len(), 3);
        // The first slice has the palette colour at the object's opacity.
        let [r, g, b] = Pie::slice_color(0);
        assert_eq!(slices[0].tint, Color32::from_rgb(r, g, b));
        assert_eq!(slices[0].plain, Color32::from_rgb(r, g, b));
        assert_eq!(slices[0].pattern, None);
        // The second takes its saved colour, alpha and hatch.
        assert_eq!(slices[1].tint, Color32::from_rgb(255, 0, 0));
        assert_eq!(slices[1].plain, faded(Color32::WHITE, 127.0 / 255.0));
        assert_eq!(slices[1].pattern, Some((texture, [12.0, 10.0])));
        assert_eq!(asked, [(Pattern::Hatch, 30, 12)]);
        // The third has no saved style.
        let [r, g, b] = Pie::slice_color(2);
        assert_eq!(slices[2].plain, Color32::from_rgb(r, g, b));
    }

    #[test]
    fn a_pdf_file_has_the_papers_and_opacities_of_the_reference() {
        // The paper of a hatched part, none for a plain one, and its opacity,
        // as GeoGebra writes these charts.
        type Fills = &'static [(Option<Color32>, f64)];
        const WHITE: Option<Color32> = Some(Color32::WHITE);
        const BLACK: Option<Color32> = Some(Color32::BLACK);
        /// What a colour holds of an opacity of 0.3.
        const LIGHT: f64 = 76.0 / 255.0;
        struct Case {
            script: &'static str,
            opacity: f64,
            /// The opacity set before the first bar or before every slice.
            first: f64,
            whole: bool,
            hatched: &'static [&'static str],
            alphas: &'static [(&'static str, &'static str)],
            fills: Fills,
        }
        let cases = [
            Case {
                script: "c = BarChart(-4, 2, {2, 2, 2, 2, 2, 2})",
                opacity: 0.3,
                first: 1.0,
                whole: false,
                hatched: &["1", "3", "4", "6"],
                alphas: &[("2", "0.4"), ("3", "1"), ("5", "1"), ("6", "0.5")],
                fills: &[
                    (BLACK, 1.0),
                    (None, 0.4),
                    (WHITE, 0.4),
                    (BLACK, 0.4),
                    (None, 1.0),
                    (WHITE, 1.0),
                ],
            },
            Case {
                script: "c = BarChart(-4, -1, {-2, -2, -2})",
                opacity: 0.3,
                first: 1.0,
                whole: false,
                hatched: &["1", "3"],
                alphas: &[("3", "0")],
                fills: &[(BLACK, 1.0), (None, LIGHT), (BLACK, LIGHT)],
            },
            // the plain bars of a chart without a fill are not painted, and
            // the opacity stays
            Case {
                script: "c = BarChart(-4, -1, {2, 2, 2})",
                opacity: 0.0,
                first: 1.0,
                whole: false,
                hatched: &["1", "3"],
                alphas: &[("2", "0.4"), ("3", "1")],
                fills: &[(BLACK, 1.0), (None, 0.0), (WHITE, 1.0)],
            },
            Case {
                script: "c = BarChart(0, 3, {-2, -2, -2})",
                opacity: 0.3,
                first: 1.0,
                whole: true,
                hatched: &[],
                alphas: &[("2", "0.7")],
                fills: &[(WHITE, 1.0), (WHITE, 1.0), (WHITE, 1.0)],
            },
            // the slices of a pie at the line opacities 102, 153 and 255
            Case {
                script: "c = PieChart({1, 1, 1, 1})",
                opacity: 0.3,
                first: 0.4,
                whole: false,
                hatched: &["1", "3", "4"],
                alphas: &[("3", "1"), ("4", "0.5")],
                fills: &[(BLACK, 0.4), (None, LIGHT), (WHITE, 0.4), (WHITE, 0.4)],
            },
            Case {
                script: "c = PieChart({1, 1, 1, 1})",
                opacity: 0.3,
                first: 0.6,
                whole: true,
                hatched: &[],
                alphas: &[],
                fills: &[(WHITE, 0.6), (WHITE, 0.6), (WHITE, 0.6), (WHITE, 0.6)],
            },
            Case {
                script: "c = PieChart({1, 1, 1, 1})",
                opacity: 0.3,
                first: 1.0,
                whole: false,
                hatched: &["1", "2"],
                alphas: &[("2", "0.5")],
                fills: &[(BLACK, 1.0), (WHITE, 1.0), (None, LIGHT), (None, LIGHT)],
            },
        ];
        let tile = Some((TextureId::User(7), [10.0, 10.0]));
        for case in cases {
            let mut c = chart_construction(case.script);
            let hatches = case
                .hatched
                .iter()
                .map(|part| tag(part, "barFillType", "1"));
            let alphas = case.alphas.iter();
            let alphas = alphas.map(|(part, alpha)| tag(part, "barAlpha", alpha));
            let id = set_tags(&mut c, "c", hatches.chain(alphas).collect());
            let parent = Parent {
                color: Color32::RED,
                opacity: case.opacity,
                fill: case.whole.then_some((
                    Pattern::Hatch,
                    Look {
                        plain: faded(Color32::WHITE, 0.3),
                        tint: faded(Color32::RED, 0.3),
                        pattern: tile,
                    },
                )),
                background: None,
                pdf: Some(case.first),
            };
            let slices = looks(
                c.chart(id).unwrap(),
                &Parts::of(&c, None, id),
                &parent,
                |color| color,
                |_| Ok(tile),
                |_, _| panic!("a part has a picture"),
            );
            assert_eq!(slices.len(), case.fills.len(), "{}", case.script);
            for (i, (slice, &(paper, opacity))) in slices.iter().zip(case.fills).enumerate() {
                let context = format!("part {} of {}", i + 1, case.script);
                let ink = slice.tint.to_opaque();
                match paper {
                    Some(paper) => {
                        assert_eq!(slice.pattern, tile, "{context}");
                        assert_eq!(slice.plain, faded(paper, opacity), "{context}");
                        assert_eq!(slice.tint, faded(ink, opacity), "{context}");
                    }
                    None => {
                        assert_eq!(slice.pattern, None, "{context}");
                        assert_eq!(slice.plain, faded(ink, opacity), "{context}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_pie_takes_the_hatching_of_its_object_under_a_saved_bar() {
        let mut c = chart_construction("p = PieChart({1, 1})");
        let id = set_tags(&mut c, "p", vec![tag("1", "barFillType", "2")]);
        let object = TextureId::User(9);
        let bar = TextureId::User(10);
        let paper = crate::draw::fill::faded(Color32::WHITE, 0.25);
        let mut asked = Vec::new();
        let slices = fills(
            c.chart(id).unwrap(),
            Color32::BLUE,
            0.25,
            &Parts::of(&c, None, id),
            Some((
                Pattern::Hatch,
                crate::draw::fill::Look {
                    plain: paper,
                    tint: Color32::WHITE,
                    pattern: Some((object, [8.0, 8.0])),
                },
            )),
            |fill| {
                asked.push(fill.pattern);
                Ok(Some((bar, [4.0, 4.0])))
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
                    tint: Color32::RED,
                    outline: Color32::RED,
                    plain: Color32::RED,
                    pattern: None,
                },
                Slice {
                    tint: Color32::GREEN,
                    outline: Color32::GREEN,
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
        let id = c.id("p").unwrap();
        let chart = c.chart(id).unwrap();
        let parts = Parts::of(&c, None, id);
        let [r, g, b] = Pie::slice_color(0);
        let faded = fills(chart, Color32::BLUE, 0.4, &parts, None, |_| Ok(None));
        assert_eq!(
            faded[0].plain,
            crate::draw::fill::faded(Color32::from_rgb(r, g, b), 0.4)
        );
        assert!(faded[0].plain.a() < 255);
        // At no opacity nothing is painted.
        let clear = fills(chart, Color32::BLUE, 0.0, &parts, None, |_| Ok(None));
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
            wb.set_fill_image(&labels, 0, png.to_vec()).unwrap();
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
