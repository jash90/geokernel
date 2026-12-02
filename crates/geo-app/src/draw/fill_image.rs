// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HatchingHandler.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawTurtle.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! A picture as a fill. The reference fills the region with the picture at
//! its own size as a texture paint anchored at the origin of the view
//! (`HatchingHandler.setTexture`), so the picture repeats over the region.

use super::fill::{faded, Look};
use eframe::egui::epaint::Vertex;
use eframe::egui::{
    pos2, Color32, ColorImage, Context, Mesh, Painter, Pos2, Shape, TextureHandle, TextureId,
    TextureOptions, TextureWrapMode,
};
use geo_app_core::fill::FillImage;
use geo_kernel::kernel::image::RasterAsset;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Frames a picture nobody drew is kept.
const KEEP_FRAMES: u64 = 600;

#[derive(Default)]
pub(super) struct Pictures {
    entries: HashMap<u64, (TextureHandle, u64)>,
    frames: u64,
}

pub(super) fn cache(ctx: &Context) -> Arc<Mutex<Pictures>> {
    // This belongs to the window and lives across empty or offscreen frames.
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Pictures>>>(eframe::egui::Id::unique(
            "fill pictures",
        ))
        .clone()
    })
}

impl Pictures {
    /// Notes a frame and forgets the pictures nobody drew for a while.
    pub fn begin_frame(&mut self) {
        self.frames += 1;
        if self.frames.is_multiple_of(64) && !self.entries.is_empty() {
            let now = self.frames;
            self.entries
                .retain(|_, (_, seen)| *seen + KEEP_FRAMES >= now);
        }
    }

    fn get(&mut self, ctx: &Context, asset: &RasterAsset) -> TextureId {
        let frames = self.frames;
        let (texture, seen) = self.entries.entry(asset.id()).or_insert_with(|| {
            let pixels =
                ColorImage::from_rgba_unmultiplied(asset.size().map(|n| n as usize), asset.rgba());
            let options = TextureOptions {
                wrap_mode: TextureWrapMode::Repeat,
                ..TextureOptions::LINEAR
            };
            let manager = ctx.tex_manager();
            let id = manager
                .write()
                .alloc("fill picture".into(), pixels.into(), options);
            (TextureHandle::new(manager, id), frames)
        });
        *seen = frames;
        texture.id()
    }
}

/// How a region filled with `image` is painted (`setTexture`). A picture of
/// the application is a drawing, which fills with the object's colour; a
/// fill without a picture paints nothing.
pub(super) fn look(
    painter: &Painter,
    image: Option<&FillImage>,
    color: Color32,
    background: Option<Color32>,
    opacity: f64,
    ghost: bool,
) -> Look {
    let asset = match image {
        Some(FillImage::Raster(asset)) => asset,
        Some(FillImage::Internal(_)) => return Look::plain(color, opacity),
        None => return Look::plain(Color32::TRANSPARENT, 1.0),
    };
    let dim = |c: Color32| if ghost { c.gamma_multiply(0.3) } else { c };
    let texture = cache(painter.ctx())
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(painter.ctx(), asset);
    Look {
        // The background of the object shows through a faded picture only.
        plain: background
            .filter(|_| opacity < 1.0)
            .map_or(Color32::TRANSPARENT, dim),
        tint: faded(dim(Color32::WHITE), opacity),
        pattern: Some((texture, asset.size().map(f64::from))),
    }
}

/// The picture a turtle shows, its middle at `at` and turned by `angle`.
pub(super) fn paint_turned(painter: &Painter, at: Pos2, angle: f64, asset: &RasterAsset) {
    let [width, height] = asset.size();
    let texture = cache(painter.ctx())
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(painter.ctx(), asset);
    // `drawImage(image, -width / 2, -height / 2)`, in whole pixels.
    let (left, top) = (-f64::from(width / 2), -f64::from(height / 2));
    let (right, bottom) = (left + f64::from(width), top + f64::from(height));
    let (sin, cos) = angle.sin_cos();
    let mut mesh = Mesh::with_texture(texture);
    for ((x, y), uv) in [
        ((left, top), pos2(0.0, 0.0)),
        ((right, top), pos2(1.0, 0.0)),
        ((right, bottom), pos2(1.0, 1.0)),
        ((left, bottom), pos2(0.0, 1.0)),
    ] {
        mesh.vertices.push(Vertex {
            pos: pos2(
                at.x + (x * cos + y * sin) as f32,
                at.y + (y * cos - x * sin) as f32,
            ),
            uv,
            color: Color32::WHITE,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}
