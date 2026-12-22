//! How an interior fill is painted on the canvas: what covers the region
//! on its own and the pattern over it, as meshes over the triangles of a
//! region (`region`).

use super::region::Triangle;
pub(super) use super::region::{Bounds, Point, Region};
use eframe::egui::epaint::Vertex;
use eframe::egui::{pos2, Color32, Mesh, Painter, Pos2, Shape, TextureId, Vec2};

/// How a fill is painted.
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    /// What covers the region on its own: the object's colour at the
    /// opacity of the fill, or white under a pattern.
    pub plain: Color32,
    /// The tint of the pattern: the object's colour.
    pub tint: Color32,
    /// The pattern's texture and its tile, in points.
    pub pattern: Option<(TextureId, [f64; 2])>,
}

impl Look {
    /// A plain fill of `color` at `opacity` (`Drawable.fill`).
    pub fn plain(color: Color32, opacity: f64) -> Self {
        Self {
            plain: faded(color, opacity),
            tint: color,
            pattern: None,
        }
    }
}

/// `color` with the opacity, as the window fades its fills.
pub(super) fn faded(color: Color32, opacity: f64) -> Color32 {
    if opacity >= 1.0 {
        color
    } else if opacity <= 0.0 || color.a() == 0 {
        Color32::TRANSPARENT
    } else {
        // Java2D composites with an eight-bit alpha. Premultiply the colour
        // after rounding alpha so the two contributions add to the same pixel.
        let alpha = f64::from(color.a());
        color.gamma_multiply(((opacity * alpha).round() / alpha) as f32)
    }
}

/// Where the area is on the screen, and how its tiles line up with the
/// device pixels.
#[derive(Clone, Copy, Debug)]
pub(super) struct Anchor {
    origin: Pos2,
    shift: Point,
}

impl Anchor {
    /// The tile grid starts at the device pixel that holds the origin of
    /// the area (the texture paint is anchored at the origin of the view).
    pub fn new(origin: Pos2, pixels_per_point: f32) -> Self {
        let density = f64::from(pixels_per_point.max(1e-6));
        let shift = |v: f32| (f64::from(v) * density).rem_euclid(1.0) / density;
        Self {
            origin,
            shift: (shift(origin.x), shift(origin.y)),
        }
    }
}

/// Paints the triangles of a region with the fill: what covers it on its
/// own, then the pattern over it.
pub(super) fn paint(painter: &Painter, anchor: &Anchor, triangles: &[Triangle], look: &Look) {
    if triangles.is_empty() {
        return;
    }
    if look.plain.a() != 0 {
        let mut mesh = Mesh::default();
        mesh.vertices.reserve(3 * triangles.len());
        mesh.indices.reserve(3 * triangles.len());
        for triangle in triangles {
            for &p in triangle {
                mesh.colored_vertex(place(anchor.origin, p), look.plain);
            }
            let n = mesh.vertices.len() as u32;
            mesh.add_triangle(n - 3, n - 2, n - 1);
        }
        painter.add(Shape::mesh(mesh));
    }
    let Some((texture, [width, height])) = look.pattern else {
        return;
    };
    let mut mesh = Mesh::with_texture(texture);
    mesh.vertices.reserve(3 * triangles.len());
    mesh.indices.reserve(3 * triangles.len());
    for triangle in triangles {
        for &p in triangle {
            mesh.vertices.push(Vertex {
                pos: place(anchor.origin, p),
                uv: pos2(
                    ((p.0 + anchor.shift.0) / width) as f32,
                    ((p.1 + anchor.shift.1) / height) as f32,
                ),
                color: look.tint,
            });
        }
        let n = mesh.vertices.len() as u32;
        mesh.add_triangle(n - 3, n - 2, n - 1);
    }
    painter.add(Shape::mesh(mesh));
}

fn place(origin: Pos2, p: Point) -> Pos2 {
    origin + Vec2::new(p.0 as f32, p.1 as f32)
}
