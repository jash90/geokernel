// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/DrawButtonWidget.java
//   source/shared/common/src/main/java/org/geogebra/common/main/settings/StyleSettings.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::super::region::{clip_convex, Bounds};
use eframe::egui::emath::RectTransform;
use eframe::egui::epaint::{tessellator::path, RoundedRect, Vertex};
use eframe::egui::{pos2, Color32, Mesh, Painter, Rect, Shape, TextureId, Vec2};

pub(super) fn paint(painter: &Painter, rect: Rect, image: Rect, uv: Rect, texture: TextureId) {
    match clipped_mesh(rect, image, uv, texture) {
        None => {
            painter.image(texture, image, uv, Color32::WHITE);
        }
        Some(mesh) if !mesh.indices.is_empty() => {
            painter.add(Shape::mesh(mesh));
        }
        Some(_) => {}
    }
}

/// None means the entire image fits, so the painter can use its ordinary quad.
fn clipped_mesh(mut rect: Rect, image: Rect, uv: Rect, texture: TextureId) -> Option<Mesh> {
    // DrawButtonWidget rounds the arc diameter before halving it. Its clip
    // path ends a pixel short of the right edge, even for a square corner.
    let radius = (f64::from(rect.width().min(rect.height())) * 0.2).round() as f32 * 0.5;
    rect.max.x -= 1.0;
    let mut mesh = Mesh::with_texture(texture);
    if !rect.is_positive() || !image.is_positive() || !rect.intersects(image) {
        return Some(mesh);
    }
    if rect.contains_rect(image) {
        // The farthest corner from the inner rectangle determines whether
        // any part of the image enters a clipped corner.
        let inner = rect.shrink(radius);
        let distance = (inner.min - image.min)
            .max(image.max - inner.max)
            .max(Vec2::ZERO);
        if distance.length_sq() <= radius * radius {
            return None;
        }
    }

    let mut path = Vec::new();
    path::rounded_rectangle(&mut path, RoundedRect::new(rect, radius));
    let outline: Vec<_> = path
        .iter()
        .map(|p| (f64::from(p.x), f64::from(p.y)))
        .collect();
    let bounds = Bounds {
        x0: f64::from(image.left()),
        y0: f64::from(image.top()),
        x1: f64::from(image.right()),
        y1: f64::from(image.bottom()),
    };
    // Map from the original destination to the original source crop, so
    // clipping a corner or the right edge cannot stretch the texture.
    let source = RectTransform::from_to(image, uv);
    for (x, y) in clip_convex(&outline, bounds) {
        let pos = pos2(x as f32, y as f32);
        mesh.vertices.push(Vertex {
            pos,
            uv: source.transform_pos_clamped(pos),
            color: Color32::WHITE,
        });
    }
    for i in 2..mesh.vertices.len() as u32 {
        mesh.add_triangle(0, i - 1, i);
    }
    Some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn button_clip_keeps_the_native_quad_for_an_inset_picture() {
        let button = Rect::from_min_size(pos2(30., 80.), vec2(116., 59.));
        let image = Rect::from_min_size(pos2(40., 85.), vec2(96., 48.));
        assert!(clipped_mesh(button, image, Rect::ZERO, TextureId::Managed(1)).is_none());
    }

    #[test]
    fn button_clip_rounds_the_corners_without_stretching_the_source_crop() {
        let button = Rect::from_min_size(pos2(40., 50.), vec2(80., 48.));
        let image = Rect::from_min_size(button.min, vec2(80., 28.));
        let uv = Rect::from_min_max(pos2(0.1, 0.2), pos2(0.9, 0.48));
        let mesh = clipped_mesh(button, image, uv, TextureId::Managed(1)).unwrap();
        assert_eq!(
            mesh.calc_bounds(),
            Rect::from_min_max(button.min, pos2(119., 78.))
        );
        assert!(mesh.vertices.len() > 4);
        assert_eq!(mesh.indices.len(), 3 * (mesh.vertices.len() - 2));
        for v in mesh.vertices {
            assert!(image.contains(v.pos));
            let x = v.pos.x - 40.;
            let y = v.pos.y - 50.;
            assert!((v.uv.x - (0.1 + x / 100.)).abs() < 1e-5);
            assert!((v.uv.y - (0.2 + y / 100.)).abs() < 1e-5);
            if y < 5. {
                let dx = x - x.clamp(5., 74.);
                assert!(dx * dx + (y - 5.).powi(2) <= 25.001);
            }
        }
    }
}
