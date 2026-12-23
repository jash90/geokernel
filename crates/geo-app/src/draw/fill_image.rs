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

mod button_clip;

// Count both the input to the SVG parser and the decoded texture. A
// changing construction colour must not retain old variants indefinitely.
const MAX_BUTTON_BYTES: usize = 128 << 20;
const MAX_BUTTON_TINTS: usize = 64;

struct Tint {
    texture: Option<TextureHandle>,
    seen: u64,
    cost: usize,
}

/// Frames a picture nobody drew is kept.
const KEEP_FRAMES: u64 = 600;

#[derive(Default)]
pub(super) struct Pictures {
    entries: HashMap<u64, (TextureHandle, u64)>,
    frames: u64,
    /// The window frame that was noted last.
    window_frame: Option<u64>,
    tints: HashMap<(u64, Color32), Tint>,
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
    /// Notes a painted view. Several views belong to one frame of the
    /// window, and a picture shown in only one of them is still in use.
    pub fn begin_view(&mut self, window_frame: u64) {
        if self.window_frame.replace(window_frame) != Some(window_frame) {
            self.begin_frame();
        }
    }

    /// Notes a frame and forgets the pictures nobody drew for a while.
    fn begin_frame(&mut self) {
        self.frames += 1;
        self.tints
            .retain(|_, entry| entry.texture.is_some() && entry.seen + 1 >= self.frames);
        if self.frames.is_multiple_of(64) && !self.entries.is_empty() {
            let now = self.frames;
            self.entries
                .retain(|_, (_, seen)| *seen + KEEP_FRAMES >= now);
        }
    }

    fn button(&mut self, ctx: &Context, asset: &RasterAsset, tint: Option<Color32>) -> TextureId {
        let Some(color) = tint.filter(|_| asset.is_svg()) else {
            return self.get(ctx, asset);
        };
        self.tinted(ctx, asset, color, || {
            asset.button_svg_pixels([color.r(), color.g(), color.b()])
        })
    }

    fn tinted(
        &mut self,
        ctx: &Context,
        asset: &RasterAsset,
        color: Color32,
        render: impl FnOnce() -> Option<Vec<u8>>,
    ) -> TextureId {
        let key = (asset.id(), color);
        if let Some(entry) = self.tints.get_mut(&key) {
            entry.seen = self.frames;
            return match &entry.texture {
                Some(texture) => texture.id(),
                None => self.get(ctx, asset),
            };
        }
        let cost = asset.rgba().len() + asset.bytes().len();
        let used = self.tints.values().map(|entry| entry.cost).sum::<usize>();
        if used + cost > MAX_BUTTON_BYTES || self.tints.len() >= MAX_BUTTON_TINTS {
            self.tints.retain(|_, entry| entry.seen == self.frames);
            if self.tints.len() >= MAX_BUTTON_TINTS
                || self.tints.values().map(|entry| entry.cost).sum::<usize>() + cost
                    > MAX_BUTTON_BYTES
            {
                return self.get(ctx, asset);
            }
        }
        // Reserve before parsing. A failed variant is charged and reused
        // until the next frame, when a retry becomes possible.
        let entry = self.tints.entry(key).or_insert(Tint {
            texture: None,
            seen: self.frames,
            cost,
        });
        let Some(rgba) = render() else {
            return self.get(ctx, asset);
        };
        let pixels = ColorImage::from_rgba_unmultiplied(asset.size().map(|n| n as usize), &rgba);
        let manager = ctx.tex_manager();
        let id = manager
            .write()
            .alloc("button SVG".into(), pixels.into(), TextureOptions::LINEAR);
        entry.texture = Some(TextureHandle::new(manager, id));
        id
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

/// How a region filled with `image` is painted (`setTexture`). An SVG
/// picture or one of the application is a drawing, which fills with the
/// object's colour; a fill without a picture paints nothing.
pub(super) fn look(
    painter: &Painter,
    image: Option<&FillImage>,
    color: Color32,
    background: Option<Color32>,
    opacity: f64,
    ghost: bool,
) -> Look {
    let asset = match image {
        Some(FillImage::Raster(asset)) if !asset.is_svg() => asset,
        Some(_) => return Look::plain(color, opacity),
        None => return Look::plain(Color32::TRANSPARENT, 1.0),
    };
    // `HatchingHandler.setTexture` first sets a colour of no opacity, and a
    // PDF file of the reference paints the picture at the opacity set last.
    if super::PDF.get() {
        return Look::plain(Color32::TRANSPARENT, 1.0);
    }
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
    tint: Option<Color32>,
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
            .button(painter.ctx(), asset, tint);
        button_clip::paint(painter, rect, image, uv, texture);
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
    fn failed_button_tints_are_charged_once_per_frame() {
        let ctx = Context::default();
        let mut pictures = Pictures::default();
        let asset = RasterAsset::decode(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"/>"#.to_vec(),
        )
        .unwrap();
        let original = pictures.get(&ctx, &asset);
        for _ in 0..2 {
            pictures.begin_frame();
            assert!(pictures.tints.is_empty());
            for i in 0..MAX_BUTTON_TINTS {
                let color = Color32::from_rgb(i as u8, 1, 2);
                assert_eq!(pictures.tinted(&ctx, &asset, color, || None), original);
                assert_eq!(
                    pictures.tinted(&ctx, &asset, color, || panic!("retried failed tint")),
                    original
                );
            }
            assert_eq!(
                pictures
                    .tints
                    .values()
                    .map(|entry| entry.cost)
                    .sum::<usize>(),
                MAX_BUTTON_TINTS * (asset.bytes().len() + asset.rgba().len())
            );
            assert_eq!(
                pictures.tinted(&ctx, &asset, Color32::WHITE, || panic!(
                    "exceeded attempt limit"
                )),
                original
            );
        }
    }

    #[test]
    fn button_tints_share_identical_colours_and_release_obsolete_variants() {
        let ctx = Context::default();
        let mut pictures = Pictures::default();
        let asset = RasterAsset::decode(br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2"/></svg>"#.to_vec()).unwrap();
        let original = pictures.get(&ctx, &asset);
        assert_eq!(pictures.button(&ctx, &asset, None), original);
        let red = pictures.button(&ctx, &asset, Some(Color32::RED));
        assert_ne!(red, original);
        pictures.begin_frame();
        assert_eq!(pictures.button(&ctx, &asset, Some(Color32::RED)), red);
        let blue = pictures.button(&ctx, &asset, Some(Color32::BLUE));
        assert_ne!(red, blue);
        for i in 0..100 {
            pictures.begin_frame();
            pictures.button(&ctx, &asset, Some(Color32::from_rgb(i, 1, 2)));
            assert!(pictures.tints.len() <= 3);
        }
        assert_eq!(pictures.get(&ctx, &asset), original);
        pictures.begin_frame();
        for i in 0..MAX_BUTTON_TINTS {
            let color = Color32::from_rgb(i as u8, 2, 1);
            assert_ne!(pictures.button(&ctx, &asset, Some(color)), original);
        }
        assert_eq!(
            pictures.button(&ctx, &asset, Some(Color32::WHITE)),
            original
        );
        pictures.begin_frame();
        assert_ne!(
            pictures.button(&ctx, &asset, Some(Color32::WHITE)),
            original
        );
    }

    #[test]
    fn a_tint_shown_in_one_of_two_views_is_rendered_once() {
        let ctx = Context::default();
        let mut pictures = Pictures::default();
        let asset = RasterAsset::decode(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"/>"#.to_vec(),
        )
        .unwrap();
        let mut rendered = 0;
        for frame in 0..4 {
            pictures.begin_view(frame);
            pictures.tinted(&ctx, &asset, Color32::RED, || {
                rendered += 1;
                Some(vec![0; 16])
            });
            // The second view of the window does not show the button.
            pictures.begin_view(frame);
        }
        assert_eq!(rendered, 1);
        pictures.begin_view(4);
        pictures.begin_view(5);
        assert!(pictures.tints.is_empty());
    }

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
