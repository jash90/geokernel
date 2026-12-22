//! Draws the meshes of an egui frame into pixels on the CPU, as the wgpu
//! renderer blends them: premultiplied colours in gamma space, one sample a
//! pixel. The export of an animation uses it, so it needs no GPU and no
//! window.

pub(crate) mod coverage;

use crate::gif::Frame;
use eframe::egui::epaint::{ImageData, Mesh, Primitive, Vertex};
use eframe::egui::{
    Color32, ColorImage, Pos2, Rect, TextureFilter, TextureId, TextureOptions, TextureWrapMode,
    TexturesDelta,
};
use std::collections::BTreeMap;

/// The textures of the context, as their current images.
#[derive(Default)]
pub(crate) struct Textures(BTreeMap<TextureId, (ColorImage, TextureOptions)>);

impl Textures {
    /// What a frame sets, before it is drawn.
    pub(crate) fn set(&mut self, delta: &mut TexturesDelta) {
        for (id, list) in delta.set.drain() {
            for d in list {
                let ImageData::Color(image) = d.image;
                match d.pos {
                    None => {
                        self.0.insert(id, ((*image).clone(), d.options));
                    }
                    Some([x, y]) => {
                        if let Some((target, options)) = self.0.get_mut(&id) {
                            copy(target, &image, x, y);
                            *options = d.options;
                        }
                    }
                }
            }
        }
    }

    /// The pixels and sampling mode of a texture.
    pub(crate) fn get(&self, id: TextureId) -> Option<(&ColorImage, TextureWrapMode)> {
        self.0
            .get(&id)
            .map(|(image, options)| (image, options.wrap_mode))
    }

    /// What a frame frees, after it is drawn.
    pub(crate) fn free(&mut self, delta: &mut TexturesDelta) {
        for id in delta.free.drain() {
            self.0.remove(&id);
        }
    }
}

fn copy(target: &mut ColorImage, part: &ColorImage, x: usize, y: usize) {
    let [tw, th] = target.size;
    let [pw, ph] = part.size;
    if pw == 0 || x + pw > tw || y + ph > th {
        return;
    }
    for (row, from) in part.pixels.chunks_exact(pw).enumerate() {
        let at = (y + row) * tw + x;
        target.pixels[at..at + pw].copy_from_slice(from);
    }
}

/// A picture of one size, drawn again and again.
pub(crate) struct Canvas {
    frame: Frame,
}

impl Canvas {
    pub(crate) fn new(width: usize, height: usize) -> Self {
        Self {
            frame: Frame {
                width,
                height,
                pixels: vec![[255; 3]; width * height],
            },
        }
    }

    pub(crate) fn frame(&self) -> &Frame {
        &self.frame
    }

    /// Draws `primitives` over white.
    pub(crate) fn draw(
        &mut self,
        primitives: &[eframe::egui::ClippedPrimitive],
        textures: &Textures,
    ) {
        self.draw_scaled(primitives, textures, 1.0, [255; 3]);
    }

    /// Draws `primitives`, tessellated at `scale` pixels a point, over `fill`.
    pub(crate) fn draw_scaled(
        &mut self,
        primitives: &[eframe::egui::ClippedPrimitive],
        textures: &Textures,
        scale: f32,
        fill: [u8; 3],
    ) {
        self.frame.pixels.fill(fill);
        for primitive in primitives {
            if let Primitive::Callback(callback) = &primitive.primitive {
                if let Some(mask) = callback.callback.downcast_ref::<coverage::Mask>() {
                    mask.paint(&mut self.frame, primitive.clip_rect, callback.rect, scale);
                }
            } else if let Primitive::Mesh(mesh) = &primitive.primitive {
                if scale == 1.0 {
                    self.mesh(mesh, primitive.clip_rect, textures);
                    continue;
                }
                let mut scaled = mesh.clone();
                for vertex in &mut scaled.vertices {
                    vertex.pos = Pos2::new(vertex.pos.x * scale, vertex.pos.y * scale);
                }
                let clip = primitive.clip_rect;
                let clip = Rect::from_min_max(
                    Pos2::new(clip.min.x * scale, clip.min.y * scale),
                    Pos2::new(clip.max.x * scale, clip.max.y * scale),
                );
                self.mesh(&scaled, clip, textures);
            }
        }
    }

    fn mesh(&mut self, mesh: &Mesh, clip: Rect, textures: &Textures) {
        let Some((image, options)) = textures.0.get(&mesh.texture_id) else {
            return;
        };
        if image.size.contains(&0) || clip.any_nan() {
            return;
        }
        let side = |v: f32, limit: usize| v.round().clamp(0.0, limit as f32) as usize;
        let clip = [
            side(clip.min.x, self.frame.width),
            side(clip.min.y, self.frame.height),
            side(clip.max.x, self.frame.width),
            side(clip.max.y, self.frame.height),
        ];
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let corner = |i: usize| mesh.vertices.get(triangle[i] as usize);
            if let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) {
                self.triangle([a, b, c], clip, image, *options);
            }
        }
    }

    fn triangle(
        &mut self,
        [a, mut b, mut c]: [&Vertex; 3],
        [left, top, right, bottom]: [usize; 4],
        image: &ColorImage,
        options: TextureOptions,
    ) {
        if [a, b, c]
            .iter()
            .any(|v| !v.pos.is_finite() || !v.uv.is_finite())
        {
            return;
        }
        let mut area = cross(a.pos, b.pos, c.pos);
        if area < 0.0 {
            std::mem::swap(&mut b, &mut c);
            area = -area;
        }
        if area == 0.0 || !area.is_finite() {
            return;
        }
        let low = |x: f32, y: f32, z: f32, from: usize| {
            (x.min(y).min(z) - 0.5).ceil().max(from as f32) as usize
        };
        let high = |x: f32, y: f32, z: f32, to: usize| {
            ((x.max(y).max(z) - 0.5).floor() + 1.0).clamp(0.0, to as f32) as usize
        };
        let xs = low(a.pos.x, b.pos.x, c.pos.x, left)..high(a.pos.x, b.pos.x, c.pos.x, right);
        let ys = low(a.pos.y, b.pos.y, c.pos.y, top)..high(a.pos.y, b.pos.y, c.pos.y, bottom);
        if xs.is_empty() {
            return;
        }
        // Most triangles have one colour and the white spot of the font
        // texture.
        let flat = a.color == b.color
            && b.color == c.color
            && a.uv == b.uv
            && b.uv == c.uv
            && sample(image, options, a.uv) == [255.0; 4];
        let edges = [
            Edge::new(b.pos, c.pos),
            Edge::new(c.pos, a.pos),
            Edge::new(a.pos, b.pos),
        ];
        for y in ys {
            let py = y as f64 + 0.5;
            let Some(row) = span(&edges, py, xs.clone()) else {
                continue;
            };
            let start = y * self.frame.width;
            for x in row {
                let pixel = &mut self.frame.pixels[start + x];
                if flat {
                    blend(pixel, a.color.to_array().map(f32::from));
                    continue;
                }
                let px = x as f64 + 0.5;
                let w = [0, 1, 2].map(|i| (edges[i].at(px, py) / area) as f32);
                let mix = |i: fn(&Vertex) -> f32| w[0] * i(a) + w[1] * i(b) + w[2] * i(c);
                let uv = Pos2::new(mix(|v| v.uv.x), mix(|v| v.uv.y));
                let texel = sample(image, options, uv);
                let color = [
                    mix(|v| f32::from(v.color.r())) * texel[0] / 255.0,
                    mix(|v| f32::from(v.color.g())) * texel[1] / 255.0,
                    mix(|v| f32::from(v.color.b())) * texel[2] / 255.0,
                    mix(|v| f32::from(v.color.a())) * texel[3] / 255.0,
                ];
                blend(pixel, color);
            }
        }
    }
}

fn cross(a: Pos2, b: Pos2, c: Pos2) -> f64 {
    let (ax, ay) = (f64::from(a.x), f64::from(a.y));
    (f64::from(b.x) - ax) * (f64::from(c.y) - ay) - (f64::from(b.y) - ay) * (f64::from(c.x) - ax)
}

/// A side of a triangle: positive inside.
struct Edge {
    dx: f64,
    dy: f64,
    base: f64,
    /// Whether a pixel centre on it belongs to the triangle, so that two
    /// triangles that share it never both draw the pixel.
    owns: bool,
}

impl Edge {
    fn new(from: Pos2, to: Pos2) -> Self {
        let (x0, y0) = (f64::from(from.x), f64::from(from.y));
        let dx = -(f64::from(to.y) - y0);
        let dy = f64::from(to.x) - x0;
        Self {
            dx,
            dy,
            base: -(x0 * dx + y0 * dy),
            owns: dx > 0.0 || (dx == 0.0 && dy > 0.0),
        }
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        self.dx * x + self.dy * y + self.base
    }

    fn inside(&self, x: f64, y: f64) -> bool {
        let v = self.at(x, y);
        v > 0.0 || (v == 0.0 && self.owns)
    }
}

/// The pixels of a row inside the triangle: it is convex, so they are one
/// run; its ends are found from the sides and put right by one test each.
fn span(edges: &[Edge; 3], y: f64, xs: std::ops::Range<usize>) -> Option<std::ops::Range<usize>> {
    let (mut from, mut to) = (xs.start as f64, xs.end as f64);
    for edge in edges {
        let rest = edge.dy * y + edge.base;
        if edge.dx == 0.0 {
            if !(rest > 0.0 || (rest == 0.0 && edge.owns)) {
                return None;
            }
        } else {
            let x = -rest / edge.dx - 0.5;
            if edge.dx > 0.0 {
                from = from.max(x.floor());
            } else {
                to = to.min(x.ceil() + 1.0);
            }
        }
    }
    if from.is_nan() || to.is_nan() || from >= to {
        return None;
    }
    let (mut from, mut to) = (from.max(0.0) as usize, to.max(0.0) as usize);
    to = to.min(xs.end);
    let inside = |x: usize| edges.iter().all(|e| e.inside(x as f64 + 0.5, y));
    while from < to && !inside(from) {
        from += 1;
    }
    while from < to && !inside(to - 1) {
        to -= 1;
    }
    (from < to).then_some(from..to)
}

fn blend(pixel: &mut [u8; 3], color: [f32; 4]) {
    let rest = 1.0 - color[3] / 255.0;
    for (to, from) in pixel.iter_mut().zip(color) {
        *to = (from + f32::from(*to) * rest).round().clamp(0.0, 255.0) as u8;
    }
}

fn wrap(i: i64, side: usize, mode: TextureWrapMode) -> usize {
    let side = side as i64;
    let i = match mode {
        TextureWrapMode::ClampToEdge => i.clamp(0, side - 1),
        TextureWrapMode::Repeat => i.rem_euclid(side),
        TextureWrapMode::MirroredRepeat => {
            let i = i.rem_euclid(2 * side);
            i.min(2 * side - 1 - i)
        }
    };
    i as usize
}

fn sample(image: &ColorImage, options: TextureOptions, uv: Pos2) -> [f32; 4] {
    let [w, h] = image.size;
    let texel = |x: i64, y: i64| -> Color32 {
        let x = wrap(x, w, options.wrap_mode);
        let y = wrap(y, h, options.wrap_mode);
        image.pixels[y * w + x]
    };
    // a hostile coordinate stays an integer
    let place = |v: f32, side: usize| (f64::from(v) * side as f64).clamp(-1e9, 1e9);
    let (x, y) = (place(uv.x, w), place(uv.y, h));
    let nearest = options.magnification == TextureFilter::Nearest;
    if nearest {
        return texel(x.floor() as i64, y.floor() as i64)
            .to_array()
            .map(f32::from);
    }
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
    let (x0, y0) = (x0 as i64, y0 as i64);
    let corners = [
        (texel(x0, y0), (1.0 - fx) * (1.0 - fy)),
        (texel(x0 + 1, y0), fx * (1.0 - fy)),
        (texel(x0, y0 + 1), (1.0 - fx) * fy),
        (texel(x0 + 1, y0 + 1), fx * fy),
    ];
    let mut out = [0.0; 4];
    for (color, weight) in corners {
        if weight > 0.0 {
            for (out, v) in out.iter_mut().zip(color.to_array()) {
                *out += f32::from(v) * weight;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, pos2, vec2, ClippedPrimitive, Stroke};

    fn render(size: (usize, usize), paint: impl FnMut(&mut egui::Ui)) -> Frame {
        let ctx = egui::Context::default();
        let mut paint = paint;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(size.0 as f32, size.1 as f32));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| paint(ui));
        let mut textures = Textures::default();
        textures.set(&mut out.textures_delta);
        let primitives = ctx.tessellate(out.shapes, 1.0);
        let mut canvas = Canvas::new(size.0, size.1);
        canvas.draw(&primitives, &textures);
        canvas.frame().clone()
    }

    fn white() -> Vertex {
        Vertex {
            pos: Pos2::ZERO,
            uv: Pos2::ZERO,
            color: Color32::WHITE,
        }
    }

    /// Triangles of the one colour, with a texture that is white.
    fn mesh(triangles: &[[Pos2; 3]], color: Color32) -> (ClippedPrimitive, Textures) {
        let mut mesh = Mesh::default();
        for t in triangles {
            let at = mesh.vertices.len() as u32;
            mesh.vertices.extend(t.map(|pos| Vertex {
                pos,
                color,
                ..white()
            }));
            mesh.indices.extend([at, at + 1, at + 2]);
        }
        let mut textures = Textures::default();
        textures.0.insert(
            TextureId::default(),
            (
                ColorImage::filled([1, 1], Color32::WHITE),
                TextureOptions::LINEAR,
            ),
        );
        let primitive = ClippedPrimitive {
            clip_rect: Rect::EVERYTHING,
            primitive: Primitive::Mesh(mesh),
        };
        (primitive, textures)
    }

    #[test]
    fn triangles_that_share_a_side_draw_each_pixel_once() {
        // a half transparent fan over the whole picture, from every corner
        let half = Color32::from_black_alpha(128);
        let corners = [
            pos2(0.0, 0.0),
            pos2(64.0, 0.0),
            pos2(64.0, 64.0),
            pos2(0.0, 64.0),
        ];
        for center in [pos2(32.0, 32.0), pos2(32.5, 31.5), pos2(7.3, 50.1)] {
            let fan: Vec<[Pos2; 3]> = (0..4)
                .map(|i| [center, corners[i], corners[(i + 1) % 4]])
                .collect();
            let (primitive, textures) = mesh(&fan, half);
            let mut canvas = Canvas::new(64, 64);
            canvas.draw(&[primitive], &textures);
            assert!(canvas.frame().pixels.iter().all(|p| *p == [127; 3]));
        }
    }

    #[test]
    fn a_rectangle_fills_its_pixels() {
        let frame = render((20, 10), |ui| {
            let rect = Rect::from_min_max(pos2(5.0, 2.0), pos2(15.0, 8.0));
            let mut mesh = Mesh::default();
            mesh.add_colored_rect(rect, Color32::from_rgb(10, 20, 30));
            ui.painter().add(mesh);
        });
        for y in 0..10 {
            for x in 0..20 {
                let inside = (5..15).contains(&x) && (2..8).contains(&y);
                let want = if inside { [10, 20, 30] } else { [255; 3] };
                assert_eq!(frame.pixels[y * 20 + x], want, "{x} {y}");
            }
        }
    }

    #[test]
    fn strokes_and_text_leave_ink_where_they_are() {
        let frame = render((120, 60), |ui| {
            ui.painter()
                .circle_filled(pos2(30.0, 30.0), 10.0, Color32::RED);
            ui.painter().line_segment(
                [pos2(60.0, 5.0), pos2(60.0, 55.0)],
                Stroke::new(2.0, Color32::BLACK),
            );
            ui.painter().text(
                pos2(90.0, 30.0),
                egui::Align2::CENTER_CENTER,
                "W",
                egui::FontId::proportional(30.0),
                Color32::BLACK,
            );
        });
        let at = |x: usize, y: usize| frame.pixels[y * 120 + x];
        assert_eq!(at(30, 30), [255, 0, 0]);
        assert_eq!(at(30, 15), [255; 3]);
        assert_eq!(at(59, 30), [0; 3]);
        let ink = (75..105)
            .flat_map(|x| (15..45).map(move |y| (x, y)))
            .filter(|&(x, y)| at(x, y)[0] < 100)
            .count();
        assert!(ink > 60, "{ink}");
    }

    #[test]
    fn hostile_vertices_draw_nothing_outside() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30] {
            let triangle = [pos2(bad, 0.0), pos2(5.0, bad), pos2(1.0, 1.0)];
            let (mut primitive, textures) = mesh(&[triangle], Color32::BLACK);
            let mut canvas = Canvas::new(8, 8);
            canvas.draw(std::slice::from_ref(&primitive), &textures);
            primitive.clip_rect = Rect::from_min_max(pos2(bad, 0.0), pos2(3.0, bad));
            canvas.draw(&[primitive], &textures);
        }
        let (mut primitive, textures) = mesh(
            &[[
                pos2(-100.0, -100.0),
                pos2(200.0, -100.0),
                pos2(-100.0, 200.0),
            ]],
            Color32::BLACK,
        );
        if let Primitive::Mesh(mesh) = &mut primitive.primitive {
            mesh.indices.extend([0, 1, 99]);
        }
        primitive.clip_rect = Rect::from_min_max(pos2(2.0, 2.0), pos2(4.0, 5.0));
        let mut canvas = Canvas::new(8, 8);
        canvas.draw(&[primitive], &textures);
        let black = canvas.frame().pixels.iter().filter(|p| **p == [0; 3]);
        assert_eq!(black.count(), 6);
    }
}
