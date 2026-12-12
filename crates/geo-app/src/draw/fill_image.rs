// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HatchingHandler.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/DrawButtonWidget.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawTurtle.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! A picture as a fill. The reference fills the region with the picture at
//! its own size as a texture paint anchored at the origin of the view
//! (`HatchingHandler.setTexture`), so the picture repeats over the region.

use super::fill::{faded, Look};
use eframe::egui::epaint::Vertex;
use eframe::egui::{
    pos2, Color32, ColorImage, Context, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureId,
    TextureOptions, TextureWrapMode, Vec2,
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

/// Destination, source coordinates, and caption centre in a button.
/// DrawButtonWidget crops raster images in whole pixels, whereas an SVG
/// scales to the area above the caption without changing aspect ratio.
fn button_layout(rect: Rect, native: Vec2, svg: bool, text_height: f32) -> (Rect, Rect, Pos2) {
    let gap = if text_height > 0.0 { 4.0 } else { 0.0 };
    let available = Vec2::new(rect.width(), (rect.height() - text_height - gap).max(0.0));
    let (image, uv, bottom) = if svg {
        let scale = (available.x / native.x).min(available.y / native.y);
        (
            Rect::from_center_size(rect.min + available * 0.5, native * scale),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            rect.top() + available.y,
        )
    } else {
        let size = Vec2::new(
            native.x.min(available.x.floor()),
            native.y.min(available.y.floor()),
        );
        let offset = (native - size) * 0.5;
        let margin = (available - size) * 0.5;
        let image = Rect::from_min_size(
            rect.min + Vec2::new(margin.x.floor(), margin.y.floor()),
            size,
        );
        let uv = Rect::from_min_size(
            pos2(offset.x.floor() / native.x, offset.y.floor() / native.y),
            Vec2::new(size.x / native.x, size.y / native.y),
        );
        (image, uv, image.bottom())
    };
    (
        image,
        uv,
        pos2(rect.center().x, bottom + gap + text_height * 0.5),
    )
}

/// Paint the picture only once, without the region fill's repetition or
/// alpha. Return the centre for the caption drawn below it.
pub(crate) fn paint_button_picture(
    painter: &Painter,
    rect: Rect,
    asset: &RasterAsset,
    text_height: f32,
) -> Pos2 {
    let [width, height] = asset.size();
    let (image, uv, caption) = button_layout(
        rect,
        Vec2::new(width as f32, height as f32),
        asset.is_svg(),
        text_height,
    );
    if image.is_positive() && painter.clip_rect().intersects(image) {
        let texture = cache(painter.ctx())
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(painter.ctx(), asset);
        painter.image(texture, image, uv, Color32::WHITE);
    }
    caption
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_picture_crops_the_middle_and_reserves_caption_space() {
        let rect = Rect::from_min_size(pos2(12.0, 18.0), Vec2::new(32.0, 48.0));
        let (image, uv, caption) = button_layout(rect, Vec2::splat(64.0), false, 12.0);
        assert_eq!(image, Rect::from_min_size(rect.min, Vec2::splat(32.0)));
        assert_eq!(uv, Rect::from_min_max(pos2(0.25, 0.25), pos2(0.75, 0.75)));
        assert_eq!(caption, pos2(28.0, 60.0));

        let (image, uv, _) = button_layout(rect, Vec2::splat(15.0), false, 0.0);
        assert_eq!(
            image,
            Rect::from_min_size(pos2(20.0, 34.0), Vec2::splat(15.0))
        );
        assert_eq!(uv, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
    }

    #[test]
    fn vector_button_picture_fits_the_space_above_the_caption() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(80.0, 60.0));
        let (image, _, caption) = button_layout(rect, Vec2::new(8.0, 4.0), true, 16.0);
        assert_eq!(image, Rect::from_min_size(rect.min, Vec2::new(80.0, 40.0)));
        assert_eq!(caption, pos2(40.0, 52.0));
    }
}
