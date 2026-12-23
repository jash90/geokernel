// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/desktop/desktop/src/main/java/org/geogebra/desktop/export/GraphicExportDialog.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! What a view paints as vector paths, for the SVG and PDF files of
//! `ExportImage`: `GraphicExportDialog.exportSVG` and `exportPDF` paint the
//! view into a vector graphics context with `TEXT_AS_SHAPES`, so text
//! becomes the outlines of its glyphs. The paths are the shapes the window
//! paints, before they become triangles.

use eframe::egui::epaint::{
    ClippedShape, ColorMode, CornerRadius, Mesh, PathStroke, Shape, Stroke, TextShape,
};
use eframe::egui::{pos2, Color32, ColorImage, FontData, FontFamily, Pos2, Rect};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

/// One piece of a path, in the points of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Segment {
    Move(Pos2),
    Line(Pos2),
    Cubic(Pos2, Pos2, Pos2),
    Close,
}

/// What the view paints, in the order it paints it.
#[derive(Debug)]
pub(crate) enum Item {
    /// A path filled by the nonzero rule and then stroked.
    Path {
        clip: Rect,
        path: Vec<Segment>,
        fill: Option<Color32>,
        stroke: Option<(f32, Color32)>,
    },
    /// A picture whose unit square (rows from the top) `transform` maps
    /// onto the view: `x = a u + c v + e`, `y = b u + d v + f`.
    Image {
        clip: Rect,
        transform: [f32; 6],
        image: ColorImage,
        tile_outline: Vec<Segment>,
    },
}

/// The outlines of the glyphs of the fonts the window draws with.
pub(crate) struct Glyphs {
    fonts: Vec<(FontFamily, Vec<Arc<FontData>>)>,
}

impl Glyphs {
    /// The fonts of the window.
    pub(crate) fn new() -> Self {
        let definitions = crate::theme::fonts();
        let fonts = definitions
            .families
            .iter()
            .map(|(family, names)| {
                let data = names
                    .iter()
                    .filter_map(|name| definitions.font_data.get(name).cloned())
                    .collect();
                (family.clone(), data)
            })
            .collect();
        Self { fonts }
    }

    /// The outline of `chr` at `size` points with its baseline origin at
    /// `origin`, turned by `angle` about `pivot`.
    fn outline(&self, family: &FontFamily, chr: char, size: f32, place: &Place) -> Vec<Segment> {
        let Some((_, fonts)) = self.fonts.iter().find(|(f, _)| f == family) else {
            return Vec::new();
        };
        for data in fonts {
            let bytes: &[u8] = (*data.font).as_ref();
            let Ok(font) = FontRef::new(bytes) else {
                continue;
            };
            let Some(glyph_id) = font.charmap().map(chr) else {
                continue;
            };
            let Some(glyph) = font.outline_glyphs().get(glyph_id) else {
                return Vec::new();
            };
            let size = size * data.tweak.scale;
            let mut pen = Pen {
                place,
                path: Vec::new(),
                at: Pos2::ZERO,
            };
            let settings = DrawSettings::unhinted(Size::new(size), LocationRef::default());
            if glyph.draw(settings, &mut pen).is_err() {
                return Vec::new();
            }
            return pen.path;
        }
        Vec::new()
    }
}

/// Where a glyph goes: its baseline origin and the turn of its text.
struct Place {
    origin: Pos2,
    pivot: Pos2,
    angle: f32,
}

impl Place {
    /// The point of the view of a point of the glyph (font units are up).
    fn point(&self, x: f32, y: f32) -> Pos2 {
        rotate(
            pos2(self.origin.x + x, self.origin.y - y),
            self.pivot,
            self.angle,
        )
    }
}

fn rotate(p: Pos2, pivot: Pos2, angle: f32) -> Pos2 {
    if angle == 0.0 {
        return p;
    }
    let (s, c) = angle.sin_cos();
    let d = p - pivot;
    pos2(pivot.x + c * d.x - s * d.y, pivot.y + s * d.x + c * d.y)
}

struct Pen<'a> {
    place: &'a Place,
    path: Vec<Segment>,
    at: Pos2,
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.place.point(x, y);
        self.path.push(Segment::Move(self.at));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.at = self.place.point(x, y);
        self.path.push(Segment::Line(self.at));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let control = self.place.point(cx0, cy0);
        let end = self.place.point(x, y);
        let start = self.at;
        // the cubic of the quadratic curve
        let c1 = start + (control - start) * (2.0 / 3.0);
        let c2 = end + (control - end) * (2.0 / 3.0);
        self.path.push(Segment::Cubic(c1, c2, end));
        self.at = end;
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let c1 = self.place.point(cx0, cy0);
        let c2 = self.place.point(cx1, cy1);
        self.at = self.place.point(x, y);
        self.path.push(Segment::Cubic(c1, c2, self.at));
    }

    fn close(&mut self) {
        self.path.push(Segment::Close);
    }
}

/// The items of the shapes a frame painted; `texture` gives the pixels of
/// the pictures meshes show.
pub(crate) fn items<'t>(
    shapes: &[ClippedShape],
    glyphs: &Glyphs,
    texture: &dyn Fn(eframe::egui::TextureId) -> Option<(&'t ColorImage, bool)>,
) -> Vec<Item> {
    let mut out = Vec::new();
    for clipped in shapes {
        let from = out.len();
        shape(&mut out, clipped.clip_rect, &clipped.shape, glyphs, texture);
        let t = clipped.transform_after_tessellation;
        if t != eframe::egui::emath::TSTransform::IDENTITY {
            for item in &mut out[from..] {
                transformed(item, t);
            }
        }
    }
    out
}

/// An item moved and scaled as its shape is after tessellation (the clip
/// is already in the space the transform maps to).
fn transformed(item: &mut Item, t: eframe::egui::emath::TSTransform) {
    match item {
        Item::Path { path, stroke, .. } => {
            transform_path(path, t);
            if let Some((width, _)) = stroke {
                *width *= t.scaling;
            }
        }
        Item::Image {
            transform,
            tile_outline,
            ..
        } => {
            transform_path(tile_outline, t);
            let [a, b, c, d, e, f] = *transform;
            let k = t.scaling;
            *transform = [
                k * a,
                k * b,
                k * c,
                k * d,
                k * e + t.translation.x,
                k * f + t.translation.y,
            ];
        }
    }
}

fn transform_path(path: &mut [Segment], t: eframe::egui::emath::TSTransform) {
    for segment in path {
        match segment {
            Segment::Move(p) | Segment::Line(p) => *p = t * *p,
            Segment::Cubic(a, b, c) => {
                *a = t * *a;
                *b = t * *b;
                *c = t * *c;
            }
            Segment::Close => {}
        }
    }
}

fn solid(color: Color32) -> Option<Color32> {
    (color.a() > 0).then_some(color)
}

fn stroked(stroke: Stroke) -> Option<(f32, Color32)> {
    (stroke.width > 0.0 && stroke.color.a() > 0).then_some((stroke.width, stroke.color))
}

fn path_stroked(stroke: &PathStroke) -> Option<(f32, Color32)> {
    match &stroke.color {
        ColorMode::Solid(color) if stroke.width > 0.0 && color.a() > 0 => {
            Some((stroke.width, *color))
        }
        _ => None,
    }
}

fn polyline(points: &[Pos2], closed: bool) -> Vec<Segment> {
    let mut path: Vec<Segment> = Vec::with_capacity(points.len() + 1);
    for (k, &p) in points.iter().enumerate() {
        path.push(if k == 0 {
            Segment::Move(p)
        } else {
            Segment::Line(p)
        });
    }
    if closed && points.len() > 2 {
        path.push(Segment::Close);
    }
    path
}

/// An ellipse of half axes `radius` turned by `angle`, as four cubic arcs.
fn ellipse(center: Pos2, (rx, ry): (f32, f32), angle: f32) -> Vec<Segment> {
    const K: f32 = 0.552_284_8;
    let at = |x: f32, y: f32| rotate(pos2(center.x + x, center.y + y), center, angle);
    vec![
        Segment::Move(at(rx, 0.0)),
        Segment::Cubic(at(rx, K * ry), at(K * rx, ry), at(0.0, ry)),
        Segment::Cubic(at(-K * rx, ry), at(-rx, K * ry), at(-rx, 0.0)),
        Segment::Cubic(at(-rx, -K * ry), at(-K * rx, -ry), at(0.0, -ry)),
        Segment::Cubic(at(K * rx, -ry), at(rx, -K * ry), at(rx, 0.0)),
        Segment::Close,
    ]
}

fn rectangle(rect: Rect, corner: CornerRadius) -> Vec<Segment> {
    if corner == CornerRadius::ZERO {
        return polyline(
            &[
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ],
            true,
        );
    }
    const K: f32 = 0.552_284_8;
    let half = rect.width().min(rect.height()) / 2.0;
    let r = |c: u8| f32::from(c).min(half);
    let (nw, ne, se, sw) = (r(corner.nw), r(corner.ne), r(corner.se), r(corner.sw));
    let (l, t, rr, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    vec![
        Segment::Move(pos2(l + nw, t)),
        Segment::Line(pos2(rr - ne, t)),
        Segment::Cubic(
            pos2(rr - ne + K * ne, t),
            pos2(rr, t + ne - K * ne),
            pos2(rr, t + ne),
        ),
        Segment::Line(pos2(rr, b - se)),
        Segment::Cubic(
            pos2(rr, b - se + K * se),
            pos2(rr - se + K * se, b),
            pos2(rr - se, b),
        ),
        Segment::Line(pos2(l + sw, b)),
        Segment::Cubic(
            pos2(l + sw - K * sw, b),
            pos2(l, b - sw + K * sw),
            pos2(l, b - sw),
        ),
        Segment::Line(pos2(l, t + nw)),
        Segment::Cubic(
            pos2(l, t + nw - K * nw),
            pos2(l + nw - K * nw, t),
            pos2(l + nw, t),
        ),
        Segment::Close,
    ]
}

fn push(
    out: &mut Vec<Item>,
    clip: Rect,
    path: Vec<Segment>,
    fill: Option<Color32>,
    stroke: Option<(f32, Color32)>,
) {
    if !path.is_empty() && (fill.is_some() || stroke.is_some()) {
        out.push(Item::Path {
            clip,
            path,
            fill,
            stroke,
        });
    }
}

fn shape<'t>(
    out: &mut Vec<Item>,
    clip: Rect,
    shape: &Shape,
    glyphs: &Glyphs,
    texture: &dyn Fn(eframe::egui::TextureId) -> Option<(&'t ColorImage, bool)>,
) {
    match shape {
        Shape::Noop | Shape::Callback(_) => {}
        Shape::Vec(shapes) => {
            for s in shapes {
                self::shape(out, clip, s, glyphs, texture);
            }
        }
        Shape::Circle(c) => push(
            out,
            clip,
            ellipse(c.center, (c.radius, c.radius), 0.0),
            solid(c.fill),
            stroked(c.stroke),
        ),
        Shape::Ellipse(e) => push(
            out,
            clip,
            ellipse(e.center, (e.radius.x, e.radius.y), e.angle),
            solid(e.fill),
            stroked(e.stroke),
        ),
        Shape::LineSegment { points, stroke } => {
            push(out, clip, polyline(points, false), None, stroked(*stroke));
        }
        Shape::Path(p) => {
            let fill = if p.closed { solid(p.fill) } else { None };
            push(
                out,
                clip,
                polyline(&p.points, p.closed),
                fill,
                path_stroked(&p.stroke),
            );
        }
        Shape::Band(band) => {
            let mut points: Vec<Pos2> = band.points.iter().map(|p| pos2(p.x, p.y.min)).collect();
            points.extend(band.points.iter().rev().map(|p| pos2(p.x, p.y.max)));
            let points: Vec<Pos2> = points
                .into_iter()
                .map(|p| rotate(p, Pos2::ZERO, band.angle))
                .collect();
            push(
                out,
                clip,
                polyline(&points, true),
                solid(band.fill),
                stroked(band.stroke),
            );
        }
        Shape::Rect(r) => push(
            out,
            clip,
            rectangle(r.rect, r.corner_radius),
            solid(r.fill),
            stroked(r.stroke),
        ),
        Shape::QuadraticBezier(q) => {
            let [a, c, b] = q.points;
            let path = vec![
                Segment::Move(a),
                Segment::Cubic(a + (c - a) * (2.0 / 3.0), b + (c - b) * (2.0 / 3.0), b),
            ];
            let mut path = path;
            if q.closed {
                path.push(Segment::Close);
            }
            let fill = if q.closed { solid(q.fill) } else { None };
            push(out, clip, path, fill, path_stroked(&q.stroke));
        }
        Shape::CubicBezier(q) => {
            let [a, c1, c2, b] = q.points;
            let mut path = vec![Segment::Move(a), Segment::Cubic(c1, c2, b)];
            if q.closed {
                path.push(Segment::Close);
            }
            let fill = if q.closed { solid(q.fill) } else { None };
            push(out, clip, path, fill, path_stroked(&q.stroke));
        }
        Shape::Text(text) => self::text(out, clip, text, glyphs),
        Shape::Mesh(mesh) => self::mesh(out, clip, mesh, texture),
    }
}

/// The glyphs of a text as outlines, filled with their colours.
fn text(out: &mut Vec<Item>, clip: Rect, text: &TextShape, glyphs: &Glyphs) {
    let galley = &text.galley;
    let sections = &galley.job.sections;
    let Some(first) = sections.first() else {
        return;
    };
    for placed in &galley.rows {
        let row = &placed.row;
        for glyph in &row.glyphs {
            if glyph.chr.is_whitespace() {
                continue;
            }
            // The format of the section the glyph is in: a glyph's own
            // colour is the one its quad was tessellated with.
            let color = row
                .visuals
                .mesh
                .vertices
                .get(glyph.first_vertex as usize)
                .filter(|_| !glyph.uv_rect.is_nothing())
                .map(|v| v.color);
            let color = match (text.override_text_color, color) {
                (Some(color), _) => color,
                (None, Some(color)) if color != Color32::PLACEHOLDER => color,
                _ => text.fallback_color,
            };
            let color = color.gamma_multiply(text.opacity_factor);
            if color.a() == 0 {
                continue;
            }
            let format = section_of(galley, glyph).map_or(&first.format, |s| &s.format);
            let place = Place {
                origin: text.pos + placed.pos.to_vec2() + glyph.pos.to_vec2(),
                pivot: text.pos,
                angle: text.angle,
            };
            let path = glyphs.outline(
                &format.font_id.family,
                glyph.chr,
                format.font_id.size,
                &place,
            );
            push(out, clip, path, Some(color), None);
        }
    }
}

/// The section of the job a glyph shows, by its place among the
/// characters of the job (a glyph's own index is private to epaint).
fn section_of<'g>(
    galley: &'g eframe::egui::Galley,
    glyph: &eframe::egui::epaint::text::Glyph,
) -> Option<&'g eframe::egui::text::LayoutSection> {
    let sections = &galley.job.sections;
    if sections.len() < 2 {
        return sections.first();
    }
    let mut index = 0;
    for placed in &galley.rows {
        for g in &placed.row.glyphs {
            if std::ptr::eq(g, glyph) {
                let byte = galley
                    .job
                    .text
                    .char_indices()
                    .filter(|(_, c)| *c != '\n')
                    .nth(index)
                    .map(|(b, _)| b)?;
                return sections
                    .iter()
                    .find(|s| (s.byte_range.start.0..s.byte_range.end.0).contains(&byte));
            }
            index += 1;
        }
    }
    None
}

/// A mesh: a picture where it shows a texture, else its triangles filled
/// with the colour of their first corner.
fn mesh<'t>(
    out: &mut Vec<Item>,
    clip: Rect,
    mesh: &Mesh,
    texture: &dyn Fn(eframe::egui::TextureId) -> Option<(&'t ColorImage, bool)>,
) {
    let white = mesh
        .vertices
        .iter()
        .all(|v| v.uv == eframe::egui::epaint::WHITE_UV);
    if white {
        // The triangles of one colour as the outline of their union; the
        // fringe that smooths an edge (a corner of no opacity) is left out.
        for (color, triangles) in by_colour(mesh) {
            let path = union_outline(&triangles);
            if !path.is_empty() {
                out.push(Item::Path {
                    clip,
                    path,
                    fill: Some(color),
                    stroke: None,
                });
            }
        }
        return;
    }
    let Some((source, repeat)) = texture(mesh.texture_id) else {
        return;
    };
    if repeat {
        let Some(transform) = image_transform(mesh, |p| (p.x, p.y)) else {
            return;
        };
        // One picture for each colour. What repeats a tile in one mesh overlaps
        // by less than a hundredth of a point (`SHARED_EDGE` of the charts), so
        // the order of the colours does not matter.
        let mut tints: Vec<(Color32, Vec<[Pos2; 3]>)> = Vec::new();
        let mut places = HashMap::new();
        for (tint, triangles) in by_colour(mesh) {
            let place = *places.entry(tint).or_insert(tints.len());
            if place == tints.len() {
                tints.push((tint, triangles));
            } else {
                tints[place].1.extend(triangles);
            }
        }
        for (tint, triangles) in tints {
            let tile_outline = union_outline(&triangles);
            if tile_outline.is_empty() {
                continue;
            }
            let pixels = source.pixels.iter().map(|&px| px * tint).collect();
            out.push(Item::Image {
                clip,
                transform,
                image: ColorImage::new(source.size, pixels),
                tile_outline,
            });
        }
    } else if let Some((transform, image)) = picture(mesh, source) {
        out.push(Item::Image {
            clip,
            transform,
            image,
            tile_outline: Vec::new(),
        });
    }
}

/// The triangles of a mesh by the colour of their first corner, a new group
/// where it changes, without those that have a corner of no opacity.
fn by_colour(mesh: &Mesh) -> Vec<(Color32, Vec<[Pos2; 3]>)> {
    let mut groups: Vec<(Color32, Vec<[Pos2; 3]>)> = Vec::new();
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corners: Vec<_> = triangle
            .iter()
            .filter_map(|&i| mesh.vertices.get(i as usize))
            .collect();
        if corners.len() != 3 || corners.iter().any(|v| v.color.a() == 0) {
            continue;
        }
        let color = corners[0].color;
        let points = [corners[0].pos, corners[1].pos, corners[2].pos];
        match groups.last_mut() {
            Some((last, triangles)) if *last == color => triangles.push(points),
            _ => groups.push((color, vec![points])),
        }
    }
    groups
}

/// The outline of a union of triangles: the edges that no other triangle runs
/// back, joined into loops. All triangles turn the same way, so the nonzero
/// rule also fills what several of them cover. One without an area is left
/// out.
fn union_outline(triangles: &[[Pos2; 3]]) -> Vec<Segment> {
    type Key = (i64, i64);
    let key = |p: Pos2| ((p.x * 256.0).round() as i64, (p.y * 256.0).round() as i64);
    let edges = || {
        let turned = triangles.iter().filter_map(|&[a, b, c]| {
            // `f32` has too few digits for a thin triangle far off the page
            let side = |p: Pos2| {
                let [x, y] = [(p.x, a.x), (p.y, a.y)].map(|(p, a)| f64::from(p) - f64::from(a));
                (x, y)
            };
            let (u, v) = (side(b), side(c));
            let turn = u.0 * v.1 - u.1 * v.0;
            let turned = if turn < 0.0 { [a, c, b] } else { [a, b, c] };
            (turn != 0.0).then_some(turned)
        });
        turned.flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)])
    };
    let mut count: HashMap<(Key, Key), u32> = HashMap::new();
    for (p, q) in edges() {
        *count.entry((key(p), key(q))).or_default() += 1;
    }
    // the boundary: from each corner, the edges that leave it
    let mut next: HashMap<Key, Vec<(Key, Pos2, Pos2)>> = HashMap::new();
    for (p, q) in edges() {
        let (a, b) = (key(p), key(q));
        match count.get_mut(&(b, a)) {
            _ if a == b => {}
            Some(back) if *back > 0 => *back -= 1,
            _ => next.entry(a).or_default().push((b, p, q)),
        }
    }
    let mut starts: Vec<Key> = next.keys().copied().collect();
    starts.sort_unstable();
    let mut path = Vec::new();
    for start in starts {
        while let Some((mut at, first, point)) = next.get_mut(&start).and_then(Vec::pop) {
            path.push(Segment::Move(first));
            path.push(Segment::Line(point));
            while at != start {
                let Some((b, _, q)) = next.get_mut(&at).and_then(Vec::pop) else {
                    break;
                };
                at = b;
                if at != start {
                    path.push(Segment::Line(q));
                }
            }
            path.push(Segment::Close);
        }
    }
    path
}

/// The part of `source` a mesh shows and the map of its unit square onto
/// the view, from the first triangle (the meshes of pictures are
/// parallelograms).
fn picture(mesh: &Mesh, source: &ColorImage) -> Option<([f32; 6], ColorImage)> {
    let [sw, sh] = source.size;
    let (mut u0, mut v0, mut u1, mut v1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for v in &mesh.vertices {
        u0 = u0.min(v.uv.x);
        v0 = v0.min(v.uv.y);
        u1 = u1.max(v.uv.x);
        v1 = v1.max(v.uv.y);
    }
    let px = |u: f32, n: usize| ((u * n as f32).round().max(0.0) as usize).min(n);
    let (x0, x1) = (px(u0, sw), px(u1, sw));
    let (y0, y1) = (px(v0, sh), px(v1, sh));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let tint = mesh.vertices.first()?.color;
    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
    for y in y0..y1 {
        for x in x0..x1 {
            pixels.push(source.pixels[y * sw + x] * tint);
        }
    }
    let image = ColorImage::new([x1 - x0, y1 - y0], pixels);
    // positions of three corners in the unit square of the part shown
    let unit = |p: Pos2| ((p.x - u0) / (u1 - u0), (p.y - v0) / (v1 - v0));
    Some((image_transform(mesh, unit)?, image))
}

fn image_transform(mesh: &Mesh, unit: impl Fn(Pos2) -> (f32, f32)) -> Option<[f32; 6]> {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .find_map(|&[a, b, c]| {
            let a = mesh.vertices.get(a as usize)?;
            let b = mesh.vertices.get(b as usize)?;
            let c = mesh.vertices.get(c as usize)?;
            let (ua, va) = unit(a.uv);
            let (ub, vb) = unit(b.uv);
            let (uc, vc) = unit(c.uv);
            let det = (ub - ua) * (vc - va) - (uc - ua) * (vb - va);
            if det.abs() < 1e-9 {
                return None;
            }
            let solve = |pa: f32, pb: f32, pc: f32| {
                let a = ((pb - pa) * (vc - va) - (pc - pa) * (vb - va)) / det;
                let c = ((ub - ua) * (pc - pa) - (uc - ua) * (pb - pa)) / det;
                (a, c, pa - a * ua - c * va)
            };
            let (ax, cx, ex) = solve(a.pos.x, b.pos.x, c.pos.x);
            let (by, dy, fy) = solve(a.pos.y, b.pos.y, c.pos.y);
            let values = [ax, by, cx, dy, ex, fy];
            values.into_iter().all(f32::is_finite).then_some(values)
        })
}

/// The opacity and colour of a premultiplied colour.
fn unmultiplied(color: Color32) -> ([u8; 3], f32) {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    ([r, g, b], f32::from(a) / 255.0)
}

fn number(out: &mut String, v: f32) {
    let v = if v.abs() < 5e-4 { 0.0 } else { v };
    let text = format!("{v:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    out.push_str(if text == "-0" { "0" } else { text });
}

/// The `d` attribute of an SVG path.
fn svg_path(path: &[Segment]) -> String {
    let mut d = String::new();
    for segment in path {
        match *segment {
            Segment::Move(p) | Segment::Line(p) => {
                d.push(if matches!(segment, Segment::Move(_)) {
                    'M'
                } else {
                    'L'
                });
                number(&mut d, p.x);
                d.push(' ');
                number(&mut d, p.y);
            }
            Segment::Cubic(a, b, c) => {
                d.push('C');
                for (k, p) in [a, b, c].into_iter().enumerate() {
                    if k > 0 {
                        d.push(' ');
                    }
                    number(&mut d, p.x);
                    d.push(' ');
                    number(&mut d, p.y);
                }
            }
            Segment::Close => d.push('Z'),
        }
    }
    d
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The items as SVG elements in the coordinates of the view; clips that
/// leave out part of `page` become clip paths.
pub(crate) fn svg(items: &[Item], page: Rect) -> String {
    let mut out = String::new();
    let mut clips: Vec<Rect> = Vec::new();
    for (item_index, item) in items.iter().enumerate() {
        let clip = match item {
            Item::Path { clip, .. } | Item::Image { clip, .. } => *clip,
        };
        let clip_attribute = if clip.contains_rect(page) {
            String::new()
        } else {
            let index = clips.iter().position(|c| *c == clip).unwrap_or_else(|| {
                let index = clips.len();
                let _ = write!(
                    out,
                    r#"<clipPath id="clip{index}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath>"#,
                    clip.left(),
                    clip.top(),
                    clip.width().max(0.0),
                    clip.height().max(0.0)
                );
                out.push('\n');
                clips.push(clip);
                index
            });
            format!(r#" clip-path="url(#clip{index})""#)
        };
        match item {
            Item::Path {
                path, fill, stroke, ..
            } => {
                let _ = write!(out, r#"<path d="{}""#, svg_path(path));
                match fill {
                    Some(color) => {
                        let (rgb, alpha) = unmultiplied(*color);
                        let _ = write!(out, r#" fill="{}""#, hex(rgb));
                        if alpha < 1.0 {
                            let _ = write!(out, r#" fill-opacity="{alpha:.3}""#);
                        }
                    }
                    None => out.push_str(r#" fill="none""#),
                }
                if let Some((width, color)) = stroke {
                    let (rgb, alpha) = unmultiplied(*color);
                    let _ = write!(
                        out,
                        r#" stroke="{}" stroke-width="{width}" stroke-linejoin="round""#,
                        hex(rgb)
                    );
                    if alpha < 1.0 {
                        let _ = write!(out, r#" stroke-opacity="{alpha:.3}""#);
                    }
                }
                out.push_str(&clip_attribute);
                out.push_str("/>\n");
            }
            Item::Image {
                transform,
                image,
                tile_outline,
                ..
            } => {
                let Some(png) = png_of(image) else {
                    continue;
                };
                let [a, b, c, d, e, f] = *transform;
                let data = base64(&png);
                if tile_outline.is_empty() {
                    let _ = write!(
                        out,
                        r#"<g{clip_attribute}><image width="1" height="1" preserveAspectRatio="none" transform="matrix({a} {b} {c} {d} {e} {f})" href="data:image/png;base64,{data}"/></g>"#,
                    );
                } else {
                    let _ = write!(
                        out,
                        r#"<pattern id="tile{item_index}" patternUnits="userSpaceOnUse" width="1" height="1" patternTransform="matrix({a} {b} {c} {d} {e} {f})"><image width="1" height="1" preserveAspectRatio="none" href="data:image/png;base64,{data}"/></pattern><path d="{}" fill="url(#tile{item_index})"{clip_attribute}/>"#,
                        svg_path(tile_outline)
                    );
                }
                out.push('\n');
            }
        }
    }
    out
}

fn png_of(image: &ColorImage) -> Option<Vec<u8>> {
    let [w, h] = image.size;
    let pixels: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|c| c.to_srgba_unmultiplied())
        .collect();
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    Some(bytes)
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(TABLE[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A page of PDF content: the operators that paint the items, the
/// opacities they use (graphics states `/GS<k>`, `ca` and `CA` both), the
/// pictures (`/Im<k>`) and the patterns (`/P<k>`) that repeat one of them:
/// the map of its unit square, with the rows from the top, onto the page and
/// its number.
pub(crate) struct PdfContent {
    pub operators: String,
    pub opacities: Vec<f32>,
    pub images: Vec<ColorImage>,
    pub patterns: Vec<([f32; 6], usize)>,
}

/// The items as PDF operators on a page of `size` points of which the
/// view's `page` rectangle fills all, `scale` points a point of the view.
pub(crate) fn pdf(items: &[Item], page: Rect, scale: f32) -> PdfContent {
    let mut ops = String::new();
    let mut opacities: Vec<f32> = Vec::new();
    let mut images = Vec::new();
    let mut patterns = Vec::new();
    // the view's coordinates: y down from the top of the area
    let (tx, ty) = (-page.left() * scale, page.bottom() * scale);
    let _ = writeln!(ops, "1 j {scale} 0 0 {} {tx} {ty} cm", -scale);
    let state = |ops: &mut String, alpha: f32, opacities: &mut Vec<f32>| {
        let alpha = (alpha * 1000.0).round() / 1000.0;
        let index = opacities
            .iter()
            .position(|&a| a == alpha)
            .unwrap_or_else(|| {
                opacities.push(alpha);
                opacities.len() - 1
            });
        let _ = write!(ops, "/GS{index} gs ");
    };
    for item in items {
        let clip = match item {
            Item::Path { clip, .. } | Item::Image { clip, .. } => *clip,
        };
        ops.push_str("q ");
        if !clip.contains_rect(page) {
            let _ = write!(
                ops,
                "{} {} {} {} re W n ",
                clip.left(),
                clip.top(),
                clip.width().max(0.0),
                clip.height().max(0.0)
            );
        }
        match item {
            Item::Path {
                path, fill, stroke, ..
            } => {
                let d = pdf_path(path);
                // the opacity of a paint is set when the item does not
                // paint with it already
                let mut current = 1.0;
                if let Some(color) = fill {
                    let ([r, g, b], alpha) = unmultiplied(*color);
                    if alpha != current {
                        state(&mut ops, alpha, &mut opacities);
                        current = alpha;
                    }
                    let _ = write!(ops, "{} {} {} rg {d}f ", channel(r), channel(g), channel(b));
                }
                if let Some((width, color)) = stroke {
                    let ([r, g, b], alpha) = unmultiplied(*color);
                    if alpha != current {
                        state(&mut ops, alpha, &mut opacities);
                    }
                    let _ = write!(
                        ops,
                        "{} {} {} RG {width} w {d}S ",
                        channel(r),
                        channel(g),
                        channel(b)
                    );
                }
            }
            Item::Image {
                transform,
                image,
                tile_outline,
                ..
            } => {
                let [a, b, c, d, e, f] = *transform;
                if tile_outline.is_empty() {
                    // the image space has its rows from the bottom: v = 1 - y
                    let _ = write!(
                        ops,
                        "{a} {b} {} {} {} {} cm /Im{} Do ",
                        -c,
                        -d,
                        c + e,
                        d + f,
                        images.len()
                    );
                } else {
                    let _ = write!(
                        ops,
                        "/Pattern cs /P{} scn {}f ",
                        patterns.len(),
                        pdf_path(tile_outline)
                    );
                    // a pattern does not take the coordinates of the view
                    let [a, c, e] = [a, c, e].map(|x| x * scale);
                    let [b, d, f] = [b, d, f].map(|y| -y * scale);
                    patterns.push(([a, b, c, d, e + tx, f + ty], images.len()));
                }
                images.push(image.clone());
            }
        }
        ops.push_str("Q\n");
    }
    PdfContent {
        operators: ops,
        opacities,
        images,
        patterns,
    }
}

/// The operators of a path.
fn pdf_path(path: &[Segment]) -> String {
    let mut d = String::new();
    for segment in path {
        match *segment {
            Segment::Move(p) => {
                number(&mut d, p.x);
                d.push(' ');
                number(&mut d, p.y);
                d.push_str(" m ");
            }
            Segment::Line(p) => {
                number(&mut d, p.x);
                d.push(' ');
                number(&mut d, p.y);
                d.push_str(" l ");
            }
            Segment::Cubic(a, b, c) => {
                for p in [a, b, c] {
                    number(&mut d, p.x);
                    d.push(' ');
                    number(&mut d, p.y);
                    d.push(' ');
                }
                d.push_str("c ");
            }
            Segment::Close => d.push_str("h "),
        }
    }
    d
}

fn channel(c: u8) -> String {
    let mut s = String::new();
    number(&mut s, f32::from(c) / 255.0);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_triangles_of_a_square_are_its_outline() {
        let (a, b, c, d) = (
            pos2(0.0, 0.0),
            pos2(1.0, 0.0),
            pos2(1.0, 1.0),
            pos2(0.0, 1.0),
        );
        let path = union_outline(&[[a, b, c], [a, c, d]]);
        let corners = path
            .iter()
            .filter(|s| matches!(s, Segment::Move(_) | Segment::Line(_)))
            .count();
        assert_eq!(corners, 4, "{path:?}");
        assert_eq!(path.last(), Some(&Segment::Close));
    }

    /// How often the lines of `path` turn around `p`.
    fn turns(path: &[Segment], p: Pos2) -> i32 {
        let mut turns = 0;
        let (mut start, mut at) = (p, p);
        for segment in path {
            let to = match *segment {
                Segment::Move(to) => {
                    (start, at) = (to, to);
                    continue;
                }
                Segment::Line(to) => to,
                Segment::Close => start,
                Segment::Cubic(..) => panic!("a curve"),
            };
            let right = (to - at).x * (p - at).y > (to - at).y * (p - at).x;
            turns += match (at.y <= p.y, to.y <= p.y) {
                (true, false) if !right => 1,
                (false, true) if right => -1,
                _ => 0,
            };
            at = to;
        }
        turns
    }

    #[test]
    fn triangles_over_each_other_leave_no_hole() {
        // the two triangles of a rectangle, which do not turn the same way
        let square = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let [a, b, c, d] = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| pos2(x, y));
            [[a, b, c], [a, d, c]]
        };
        let big = square(0.0, 0.0, 4.0, 4.0);
        for (other, points) in [
            (big, [(1.0, 2.0, 2), (3.0, 1.0, 2), (5.0, 2.0, 0)]),
            (
                square(2.0, 0.0, 6.0, 4.0),
                [(1.0, 2.0, 1), (3.0, 1.0, 2), (5.0, 2.0, 1)],
            ),
            (
                square(4.0, 0.0, 6.0, 4.0),
                [(1.0, 2.0, 1), (5.0, 1.0, 1), (7.0, 2.0, 0)],
            ),
        ] {
            let path = union_outline(&[big, other].concat());
            for (x, y, times) in points {
                assert_eq!(turns(&path, pos2(x, y)).abs(), times, "{x} {y}: {path:?}");
            }
        }
    }

    /// A mesh of squares beside each other, one of every colour.
    fn squares(texture: eframe::egui::TextureId, colours: &[Color32]) -> Mesh {
        let mut mesh = Mesh::with_texture(texture);
        for (i, &color) in colours.iter().enumerate() {
            let rect =
                Rect::from_min_size(pos2(20.0 * i as f32, 0.0), eframe::egui::vec2(10.0, 10.0));
            let uv = Rect::from_min_max(rect.min / 10.0, rect.max / 10.0);
            mesh.add_rect_with_uv(rect, uv, color);
        }
        mesh
    }

    #[test]
    fn a_pattern_is_one_picture_for_each_of_its_colours() {
        let tile = ColorImage::filled([10, 10], Color32::WHITE);
        let (red, blue) = (Color32::RED, Color32::BLUE);
        let mesh = squares(
            eframe::egui::TextureId::User(1),
            &[red, blue, red, blue, red],
        );
        let mut items = Vec::new();
        super::mesh(&mut items, Rect::EVERYTHING, &mesh, &|_| {
            Some((&tile, true))
        });
        let fills = items.iter().map(|item| match item {
            Item::Image {
                image,
                tile_outline,
                ..
            } => {
                let starts = tile_outline
                    .iter()
                    .filter(|s| matches!(s, Segment::Move(_)));
                (image.pixels[0], starts.count())
            }
            Item::Path { .. } => panic!("a path"),
        });
        assert_eq!(fills.collect::<Vec<_>>(), [(red, 3), (blue, 2)]);
    }

    #[test]
    fn triangles_without_an_area_have_no_outline() {
        // written with three digits, the corners would not be on one line
        let flat = [
            pos2(0.0, 0.0),
            pos2(1000.0, 1.0 / 4096.0),
            pos2(3000.0, 3.0 / 4096.0),
        ];
        assert_eq!(union_outline(&[flat, flat]).len(), 0);
    }

    #[test]
    fn a_thin_triangle_that_reaches_far_outside_the_page_keeps_its_outline() {
        // the sides from its first corner have equal coordinates as `f32`
        let far = 67_108_864.0;
        let thin = [pos2(-far, -far), pos2(300.0, 302.0), pos2(far, far)];
        assert_eq!(union_outline(&[thin]).len(), 4);
    }

    #[test]
    fn a_pdf_pattern_has_its_first_tile_where_the_view_has_it() {
        let corners = [(30.0, 40.0), (38.0, 40.0), (38.0, 56.0)].map(|(x, y)| pos2(x, y));
        let page = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 120.0));
        let item = Item::Image {
            clip: page,
            transform: [4.0, 0.0, 0.0, 8.0, 30.0, 40.0],
            image: ColorImage::filled([1, 1], Color32::RED),
            tile_outline: union_outline(&[corners]),
        };
        let content = pdf(&[item], page, 2.0);
        // (30, 40) of the view is 20 to the right of the page's left edge and
        // 80 above its bottom, at two points a pixel
        assert_eq!(content.patterns, [([8.0, 0.0, 0.0, -16.0, 40.0, 160.0], 0)]);
        assert_eq!(content.images.len(), 1);
    }

    #[test]
    fn base64_pads_the_last_group() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn a_glyph_outline_is_a_closed_path_on_its_baseline() {
        let glyphs = Glyphs::new();
        let place = Place {
            origin: pos2(10.0, 20.0),
            pivot: pos2(10.0, 20.0),
            angle: 0.0,
        };
        let path = glyphs.outline(&FontFamily::Proportional, 'x', 16.0, &place);
        assert!(path.contains(&Segment::Close));
        let ys = path.iter().filter_map(|s| match s {
            Segment::Move(p) | Segment::Line(p) => Some(p.y),
            _ => None,
        });
        let (low, high) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
        // an x sits on the baseline and rises about half the size
        assert!((high - 20.0).abs() < 0.5, "{high}");
        assert!(low < 15.0 && low > 8.0, "{low}");
    }
}
