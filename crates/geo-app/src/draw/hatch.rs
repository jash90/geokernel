// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HatchingHandler.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The tile of a fill pattern as a texture. The reference draws the tile
//! into an image and fills the region with it as a texture paint anchored
//! at the origin of the view (`HatchingHandler.getHatchingTexture`). Here
//! the tile of `geo_app_core::hatching::tile` is rasterized once per look and
//! pixel density, kept while objects draw it, and mapped with coordinates
//! that wrap: one mesh covers a region of any size. The tile is white; the
//! mesh tints it with the object's colour.

use eframe::egui::epaint::text::Glyph;
use eframe::egui::{
    Color32, ColorImage, Context, FontId, TextureHandle, TextureId, TextureOptions, TextureWrapMode,
};
use geo_app_core::fill::Fill;
use geo_app_core::hatching::{self, Mark, Pattern, Tile};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use vello_cpu::{
    color::AlphaColor,
    kurbo::{self, Affine, Shape as _},
    Pixmap, RenderContext, Resources,
};

/// Frames a tile nobody drew is kept, and those one is kept while the tiles
/// take more than [`MAX_BYTES`].
const KEEP_FRAMES: u64 = 600;
const KEEP_FRAMES_FULL: u64 = 4;

/// The tiles one drawing of a view shows for its objects, and as many for
/// the bars and slices of its charts, and the bytes of their pixels. A file
/// can name 200,000 different ones, and the largest takes 5 MB.
const MAX_TILES: usize = 128;
const MAX_BYTES: usize = 64 << 20;

/// The font size the symbol is drawn at (`24 * exportScale`).
const SYMBOL_FONT: f32 = 24.0;

thread_local! {
    static RASTERED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static READ_ATLAS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Tiles this thread has rasterized so far.
#[cfg(test)]
pub(crate) fn tiles_rastered() -> u64 {
    RASTERED.with(std::cell::Cell::get)
}

/// Times this thread has copied the font atlas to cut a symbol out of it.
#[cfg(test)]
pub(crate) fn atlas_reads() -> u64 {
    READ_ATLAS.with(std::cell::Cell::get)
}

/// Where the symbol's pixels are in the font atlas, and where they go
/// relative to its baseline (in points). Compared each frame with the
/// layout's own: the atlas is cleared when it fills, and a rect then
/// shows another glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stamp {
    min: [u16; 2],
    max: [u16; 2],
    offset: [f32; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    pattern: Pattern,
    /// The angle and the distance the tile is drawn with (`hatching::drawn`).
    drawn: (i32, i32),
    /// The stroke's width; a dashed object's pattern strokes are full.
    stroke: u32,
    /// The glyph of the symbols pattern.
    symbol: Option<char>,
    density: u32,
}

struct Entry {
    texture: TextureHandle,
    /// The size of the tile in points.
    size: [f64; 2],
    bytes: usize,
    glyph: Option<Stamp>,
}

/// The hatch of a fill, or of one bar or slice.
#[derive(Clone, Copy)]
pub(super) struct Hatch<'a> {
    pub pattern: Pattern,
    pub angle: i32,
    pub distance: i32,
    pub symbol: Option<&'a str>,
}

impl<'a> From<&'a Fill> for Hatch<'a> {
    fn from(fill: &'a Fill) -> Self {
        Self {
            pattern: fill.pattern,
            angle: fill.angle,
            distance: fill.distance,
            symbol: fill.symbol.as_deref(),
        }
    }
}

/// Whose fill a tile is for: the regions of objects keep their patterns
/// however many the bars of a chart have.
#[derive(Clone, Copy)]
pub(super) enum User {
    Object,
    Part,
}

/// The drawing shows as many patterns as it may: the region is filled
/// without one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Full;

/// The tiles a drawing has used.
#[derive(Clone, Copy, Default)]
struct Used {
    tiles: usize,
    bytes: usize,
    full: bool,
}

impl Used {
    /// Counts one more of `tiles` and `bytes`. The first that is refused
    /// ends it, so that each frame picks the same ones.
    fn add(&mut self, tiles: usize, bytes: usize) -> Result<(), Full> {
        self.tiles += tiles;
        self.bytes += bytes;
        self.full |= self.tiles > MAX_TILES || self.bytes > MAX_BYTES;
        if self.full {
            Err(Full)
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
pub(super) struct Tiles {
    entries: HashMap<Key, Entry>,
    seen: HashMap<Key, u64>,
    frames: u64,
    /// By [`User`].
    used: [Used; 2],
}

fn tiles(painter: &eframe::egui::Painter) -> Arc<Mutex<Tiles>> {
    // This belongs to the window and lives across empty or offscreen frames.
    painter.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Tiles>>>(eframe::egui::Id::unique(
            "fill pattern tiles",
        ))
        .clone()
    })
}

/// The symbol of a hatch as the fonts lay it out: the ascent and the row
/// height of the font the tile is sized with, and where its pixels are.
fn symbol(ctx: &Context, text: &str, distance: i32) -> Option<((f64, f64), Stamp)> {
    // Only the first glyph of a symbol is drawn, however long a file made it.
    let character = text.chars().next()?;
    let text = &text[..character.len_utf8()];
    let font = crate::theme::fill_symbol_font(ctx, SYMBOL_FONT, character);
    if !ctx.fonts_mut(|fonts| fonts.has_glyph(&font, character)) {
        return None;
    }
    let measured_font = FontId::new(hatching::symbol_size(distance) as f32, font.family.clone());
    let white = Color32::WHITE;
    let measured =
        ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), measured_font, white));
    let drawn = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, white));
    let big = first_glyph(&measured)?;
    let small = first_glyph(&drawn)?;
    let rect = small.uv_rect;
    if rect.min == rect.max || rect.size[0] <= 0.0 || rect.size[1] <= 0.0 {
        return None;
    }
    Some((
        (
            f64::from(big.font_ascent),
            f64::from(big.font_height - big.font_ascent),
        ),
        Stamp {
            min: rect.min,
            max: rect.max,
            offset: [small.pos.x + rect.offset.x, rect.offset.y],
        },
    ))
}

fn first_glyph(galley: &eframe::egui::Galley) -> Option<&Glyph> {
    galley.rows.first()?.row.glyphs.first()
}

/// The pixels of `glyph`, cut out of the font atlas.
fn cut_out(ctx: &Context, glyph: Stamp) -> Option<ColorImage> {
    READ_ATLAS.with(|n| n.set(n.get() + 1));
    let atlas = ctx.fonts(|fonts| fonts.image());
    let ([x0, y0], [x1, y1]) = (glyph.min, glyph.max);
    let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
    if x1 > atlas.width() || y1 > atlas.height() || x1 <= x0 || y1 <= y0 {
        return None;
    }
    let atlas = &atlas;
    let pixels = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| atlas[(x, y)]))
        .collect();
    Some(ColorImage::new([x1 - x0, y1 - y0], pixels))
}

fn point((x, y): (f64, f64)) -> kurbo::Point {
    (x, y).into()
}

/// `HatchingHandler` drawing into the 3 x 3 grid; the transform moves the
/// tile's cell to the texture.
fn draw(raster: &mut RenderContext, tile: &Tile, stroke: f64) {
    let (left, top) = (f64::from(tile.left), f64::from(tile.top));
    let at = |p: (f64, f64)| point((p.0 - left, p.1 - top));
    let white = || AlphaColor::from_rgba8(255, 255, 255, 255);
    let path = |points: &[(f64, f64)]| {
        let mut path = kurbo::BezPath::new();
        if let Some(&first) = points.first() {
            path.move_to(at(first));
            for &p in &points[1..] {
                path.line_to(at(p));
            }
        }
        path
    };
    let rect = |[x, y, width, height]: [f64; 4]| {
        kurbo::Rect::new(x - left, y - top, x - left + width, y - top + height)
    };
    // EuclidianStatic's full decoration stroke uses round caps and joins.
    let pen = || kurbo::Stroke::new(stroke);
    for mark in &tile.marks {
        match mark {
            Mark::Line([a, b]) => {
                raster.set_paint(white());
                raster.set_stroke(pen());
                raster.stroke_path(&kurbo::Line::new(at(*a), at(*b)).to_path(0.1));
            }
            Mark::Frame(bounds) => {
                raster.set_paint(white());
                raster.set_stroke(pen());
                raster.stroke_path(&rect(*bounds).to_path(0.1));
            }
            Mark::Block(bounds) => {
                raster.set_paint(white());
                raster.fill_rect(&rect(*bounds));
            }
            Mark::Path(points) => {
                raster.set_paint(white());
                raster.set_stroke(pen());
                raster.stroke_path(&path(points));
            }
            Mark::Polygon(points) => {
                raster.set_paint(white());
                raster.fill_path(&path(points));
            }
            Mark::Disc(at_origin, diameter) => {
                raster.set_paint(white());
                let [x, y] = [at_origin.0 - left, at_origin.1 - top];
                raster.fill_path(
                    &kurbo::Ellipse::from_rect(kurbo::Rect::new(x, y, x + diameter, y + diameter))
                        .to_path(0.1),
                );
            }
            // Drawn after the raster, from the font atlas.
            Mark::Symbol(_) => {}
        }
    }
}

/// The pixels of a tile drawn at `density` device pixels to a point.
fn pixels(tile: &Tile, density: f64) -> [u16; 2] {
    [tile.width, tile.height].map(|points| ((f64::from(points) * density).round() as u16).max(1))
}

/// The tile as it is drawn for the screen: rasterized at `density` device
/// pixels to a point, with the symbol over it.
fn rasterize(
    tile: &Tile,
    stroke: f64,
    density: f64,
    symbol: Option<(&ColorImage, [f32; 2], f64)>,
) -> ColorImage {
    RASTERED.with(|n| n.set(n.get() + 1));
    let [width, height] = pixels(tile, density);
    let mut context = RenderContext::new(width, height);
    context.set_transform(Affine::scale(density));
    draw(&mut context, tile, stroke);
    let mut pixmap = Pixmap::new(width, height);
    context.render(&mut pixmap, &mut Resources::new());
    let mut pixels: Vec<Color32> = pixmap
        .data_as_u8_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| Color32::from_rgba_premultiplied(px[0], px[1], px[2], px[3]))
        .collect();
    if let Some((glyph, [offset_x, offset_y], baseline)) = symbol {
        // `drawString(symbol, 0, ascent)`: the baseline of the larger font.
        let at = |v: f64| (v * density).round() as i64;
        let (x0, y0) = (at(f64::from(offset_x)), at(baseline + f64::from(offset_y)));
        for (gy, row) in glyph.pixels.chunks(glyph.size[0]).enumerate() {
            for (gx, &source) in row.iter().enumerate() {
                let (x, y) = (x0 + gx as i64, y0 + gy as i64);
                if x < 0 || y < 0 || x >= i64::from(width) || y >= i64::from(height) {
                    continue;
                }
                // Over: both are premultiplied.
                let under = pixels[y as usize * usize::from(width) + x as usize];
                let keep = f32::from(255 - source.a()) / 255.0;
                pixels[y as usize * usize::from(width) + x as usize] =
                    Color32::from_rgba_premultiplied(
                        source.r() + (f32::from(under.r()) * keep) as u8,
                        source.g() + (f32::from(under.g()) * keep) as u8,
                        source.b() + (f32::from(under.b()) * keep) as u8,
                        source.a() + (f32::from(under.a()) * keep) as u8,
                    );
            }
        }
    }
    ColorImage::new([usize::from(width), usize::from(height)], pixels)
}

impl Tiles {
    /// Notes a drawing of a view and forgets the tiles nobody drew for a while.
    pub fn begin_frame(&mut self) {
        self.frames += 1;
        self.used = Default::default();
        let full = self
            .entries
            .values()
            .map(|entry| entry.bytes)
            .sum::<usize>()
            > MAX_BYTES;
        if (full || self.frames.is_multiple_of(64)) && !self.seen.is_empty() {
            let now = self.frames;
            let keep = if full { KEEP_FRAMES_FULL } else { KEEP_FRAMES };
            self.entries
                .retain(|key, _| self.seen.get(key).is_some_and(|&seen| seen + keep >= now));
            self.seen.retain(|key, _| self.entries.contains_key(key));
        }
    }

    /// The texture of the tile of `hatch`, stroked `stroke` points wide, and
    /// the tile's size in points. `None` while the symbol has no glyph in
    /// the font atlas.
    pub fn get<'a>(
        &mut self,
        ctx: &Context,
        hatch: impl Into<Hatch<'a>>,
        stroke: f32,
        user: User,
    ) -> Result<Option<(TextureId, [f64; 2])>, Full> {
        let hatch = hatch.into();
        // HatchingHandler creates its desktop pattern image at one pixel
        // per tile unit. TexturePaint scales that image with the view.
        // Symbols still come from the context's device-density font atlas.
        let density = if hatch.pattern == Pattern::Symbols {
            ctx.pixels_per_point()
        } else {
            1.0
        };
        let key = Key {
            pattern: hatch.pattern,
            drawn: hatching::drawn(hatch.angle, hatch.distance),
            stroke: stroke.to_bits(),
            symbol: hatch
                .symbol
                .and_then(|text| text.chars().next())
                .filter(|_| hatch.pattern == Pattern::Symbols),
            density: density.to_bits(),
        };
        let used = &mut self.used[user as usize];
        if self.seen.get(&key) == Some(&self.frames) {
            let entry = self.entries.get(&key);
            return Ok(entry.map(|entry| (entry.texture.id(), entry.size)));
        }
        used.add(1, 0)?;
        let (font, glyph) = match hatch.symbol {
            Some(text) if hatch.pattern == Pattern::Symbols => {
                let Some((font, glyph)) = symbol(ctx, text, hatch.distance) else {
                    self.entries.remove(&key);
                    self.seen.insert(key, self.frames);
                    return Ok(None);
                };
                (Some(font), Some(glyph))
            }
            _ => (None, None),
        };
        if let Some(entry) = self.entries.get(&key).filter(|entry| entry.glyph == glyph) {
            used.add(0, entry.bytes)?;
            self.seen.insert(key, self.frames);
            return Ok(Some((entry.texture.id(), entry.size)));
        }
        let tile = hatching::tile(hatch.pattern, hatch.angle, hatch.distance, font);
        let [width, height] = pixels(&tile, f64::from(density)).map(usize::from);
        let bytes = 4 * width * height;
        used.add(0, bytes)?;
        let cut = match glyph {
            Some(glyph) => {
                let baseline = tile
                    .marks
                    .iter()
                    .find_map(|mark| match mark {
                        Mark::Symbol(y) => Some(*y),
                        _ => None,
                    })
                    .unwrap_or(0.0);
                let Some(image) = cut_out(ctx, glyph) else {
                    return Ok(None);
                };
                Some((image, glyph.offset, baseline))
            }
            None => None,
        };
        let image = rasterize(
            &tile,
            f64::from(stroke),
            f64::from(density),
            cut.as_ref()
                .map(|(image, offset, baseline)| (image, *offset, *baseline)),
        );
        let options = TextureOptions {
            wrap_mode: TextureWrapMode::Repeat,
            ..TextureOptions::LINEAR
        };
        // TexturePaint's anchor is the logical rectangle of the tile,
        // independent of any rounding in the source image.
        let size = [f64::from(tile.width), f64::from(tile.height)];
        let entry = match self.entries.remove(&key) {
            // The same tile with another glyph under its symbol.
            Some(mut entry) if entry.size == size => {
                entry.texture.set(image, options);
                entry
            }
            _ => Entry {
                texture: ctx.load_texture("fill pattern", image, options),
                size,
                bytes,
                glyph: None,
            },
        };
        let texture = entry.texture.id();
        self.entries.insert(key.clone(), Entry { glyph, ..entry });
        self.seen.insert(key, self.frames);
        Ok(Some((texture, size)))
    }
}

/// The cache of a painter's context.
pub(super) fn cache(painter: &eframe::egui::Painter) -> Arc<Mutex<Tiles>> {
    tiles(painter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::epaint::ImageData;

    fn context() -> Context {
        let ctx = Context::default();
        ctx.set_fonts(crate::theme::fonts());
        let mut first = ctx.run_ui(eframe::egui::RawInput::default(), |_| {});
        first.textures_delta.clear();
        ctx
    }

    fn fill(pattern: Pattern, distance: i32, symbol: Option<&str>) -> Fill {
        Fill {
            pattern,
            angle: 45,
            distance,
            symbol: symbol.map(str::to_owned),
            inverse: false,
            image: None,
            image_name: None,
        }
    }

    /// The tile of `fill`, and the pixels the context was given for it.
    fn tile(ctx: &Context, tiles: &mut Tiles, fill: &Fill) -> (TextureId, [f64; 2], ColorImage) {
        let (texture, size) = tiles.get(ctx, fill, 2.5, User::Object).unwrap().unwrap();
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |_| {});
        let keys: Vec<_> = out.textures_delta.set.keys().copied().collect();
        let image = out
            .textures_delta
            .set
            .get(&texture)
            .and_then(|updates| updates.last())
            .map(|delta| match &delta.image {
                ImageData::Color(image) => (**image).clone(),
            });
        // A frame's output must not be dropped with uploads pending.
        out.textures_delta.clear();
        let image = image.unwrap_or_else(|| panic!("the tile was not uploaded: {keys:?}"));
        (texture, size, image)
    }

    /// Luminance coverage of a pixel, 0 to 255.
    fn cover(image: &ColorImage, x: usize, y: usize) -> u8 {
        image[(x, y)].a()
    }

    #[test]
    fn a_fractional_scale_keeps_the_logical_period_and_source_raster() {
        let ctx = context();
        ctx.set_pixels_per_point(1.25);
        let mut frame = ctx.run_ui(Default::default(), |_| {});
        frame.textures_delta.clear();
        let mut tiles = Tiles::default();
        let (_, size, image) = tile(&ctx, &mut tiles, &fill(Pattern::Hatch, 10, None));
        assert_eq!(image.size, [14, 14]);
        assert_eq!(size, [14.0, 14.0]);
    }

    #[test]
    fn a_hatch_tile_is_transparent_between_its_lines_and_kept() {
        let ctx = context();
        let mut tiles = Tiles::default();
        let (texture, size, image) = tile(&ctx, &mut tiles, &fill(Pattern::Hatch, 10, None));
        assert_eq!(size, [14.0, 14.0]);
        assert_eq!(image.size, [14, 14]);
        // The diagonal of the tile is drawn; a corner of a cell is not.
        // The line is the diagonal x + y = 14 of the tile: a pixel on it is
        // drawn, the corners of the cells are not.
        assert!(cover(&image, 7, 7) > 200);
        assert_eq!(cover(&image, 2, 2), 0);
        assert_eq!(cover(&image, 11, 11), 0);
        let (rastered, reads) = (tiles_rastered(), atlas_reads());
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        for _ in 0..3 {
            let (again, again_size) = tiles
                .get(&ctx, &fill(Pattern::Hatch, 10, None), 2.5, User::Object)
                .unwrap()
                .unwrap();
            assert_eq!((again, again_size), (texture, size));
        }
        // Drawn again from the same texture: nothing is rasterized or
        // uploaded.
        assert_eq!(tiles_rastered(), rastered);
        assert_eq!(atlas_reads(), reads);
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |_| {});
        assert!(out.textures_delta.set.is_empty());
        out.textures_delta.clear();
        // Another look is another texture.
        let (other, other_size) = tiles
            .get(&ctx, &fill(Pattern::Hatch, 20, None), 2.5, User::Object)
            .unwrap()
            .unwrap();
        assert_eq!(other_size, [28.0, 28.0]);
        assert_ne!(other, texture);
        assert_eq!(tiles_rastered(), rastered + 1);
        // A thicker stroke is another tile too.
        let (thick, _) = tiles
            .get(&ctx, &fill(Pattern::Hatch, 10, None), 5.0, User::Object)
            .unwrap()
            .unwrap();
        assert_ne!(thick, texture);
    }

    #[test]
    fn a_chessboard_tile_has_its_two_cells() {
        let ctx = context();
        let mut tiles = Tiles::default();
        // Upright: a cell at the corner of the tile, the other diagonally
        // across.
        let upright = Fill {
            angle: 0,
            ..fill(Pattern::Chessboard, 10, None)
        };
        let (_, size, image) = tile(&ctx, &mut tiles, &upright);
        assert_eq!(size, [20.0, 20.0]);
        assert!(cover(&image, 2, 2) > 250);
        assert!(cover(&image, 12, 12) > 250);
        assert_eq!(cover(&image, 12, 2), 0);
        assert_eq!(cover(&image, 2, 12), 0);
        // At 45 degrees the cells are two triangles, top and bottom.
        let (_, size, image) = tile(&ctx, &mut tiles, &fill(Pattern::Chessboard, 10, None));
        assert_eq!(size, [16.0, 16.0]);
        assert!(cover(&image, 8, 3) > 250, "{:?}", image[(8, 3)]);
        assert!(cover(&image, 8, 13) > 250, "{:?}", image[(8, 13)]);
        assert_eq!(cover(&image, 1, 3), 0);
        assert_eq!(cover(&image, 15, 13), 0);
    }

    #[test]
    fn a_symbol_tile_carries_the_glyph_once() {
        let ctx = context();
        let mut tiles = Tiles::default();
        let (texture, size, image) = tile(&ctx, &mut tiles, &fill(Pattern::Symbols, 10, Some("$")));
        // Three times the rounded line height of the 25 point font over
        // three.
        assert!(
            size[0] == size[1] && (24.0..=36.0).contains(&size[0]),
            "{size:?}"
        );
        let [w, h] = image.size;
        assert_eq!([w, h], [size[0] as usize, size[1] as usize]);
        let ink: Vec<_> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| cover(&image, x, y) > 0)
            .collect();
        assert!(ink.len() > 40, "{ink:?}");
        let (xmin, xmax) = ink
            .iter()
            .fold((usize::MAX, 0), |(lo, hi), &(x, _)| (lo.min(x), hi.max(x)));
        let (ymin, ymax) = ink
            .iter()
            .fold((usize::MAX, 0), |(lo, hi), &(_, y)| (lo.min(y), hi.max(y)));
        // Drawn at x 0 in a 24 point font: narrow, and as tall as a dollar.
        assert!(xmax - xmin < w / 2, "{xmin} {xmax} {w}");
        assert!(ymax - ymin > 14, "{ymin} {ymax}");
        // The glyph hangs on the baseline of the larger font, below the
        // top of the tile.
        assert!(ymin > 0, "{ymin}");
        assert!(ymax < h - 1, "{ymax} {h}");
        // Another symbol is another texture, read from the atlas again.
        let reads = atlas_reads();
        let (other, _, _) = tile(&ctx, &mut tiles, &fill(Pattern::Symbols, 10, Some("#")));
        assert_ne!(other, texture);
        assert_eq!(atlas_reads(), reads + 1);
    }

    #[test]
    fn a_symbol_without_a_glyph_in_the_fonts_draws_nothing() {
        let ctx = context();
        let mut tiles = Tiles::default();
        assert!(tiles
            .get(
                &ctx,
                &fill(Pattern::Symbols, 10, Some("\u{10ffff}")),
                2.5,
                User::Object
            )
            .unwrap()
            .is_none());
        assert_eq!(tiles_rastered(), 0);
    }

    #[test]
    fn fill_picker_symbols_have_glyphs() {
        let ctx = context();
        let mut tiles = Tiles::default();
        for character in crate::properties::fill_symbols() {
            let character = character.to_string();
            let (_, _, image) = tile(
                &ctx,
                &mut tiles,
                &fill(Pattern::Symbols, 14, Some(&character)),
            );
            assert!(
                image.pixels.iter().any(|pixel| pixel.a() > 0),
                "{character}"
            );
        }
    }

    #[test]
    fn tiles_nobody_draws_are_forgotten() {
        let ctx = context();
        let mut tiles = Tiles::default();
        let (texture, _) = tiles
            .get(&ctx, &fill(Pattern::Hatch, 10, None), 2.5, User::Object)
            .unwrap()
            .unwrap();
        for _ in 0..64 {
            tiles.begin_frame();
        }
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |_| {});
        assert!(!out.textures_delta.free.contains(&texture));
        out.textures_delta.clear();
        // Asked for now and then, it stays.
        for _ in 0..KEEP_FRAMES / 2 {
            for _ in 0..128 {
                tiles.begin_frame();
            }
            let (again, _) = tiles
                .get(&ctx, &fill(Pattern::Hatch, 10, None), 2.5, User::Object)
                .unwrap()
                .unwrap();
            assert_eq!(again, texture);
        }
        for _ in 0..KEEP_FRAMES * 2 {
            tiles.begin_frame();
        }
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |_| {});
        assert!(out.textures_delta.free.contains(&texture));
        out.textures_delta.clear();
    }

    #[test]
    fn a_drawing_uses_a_bounded_number_of_tiles_for_each_user() {
        let ctx = context();
        let mut tiles = Tiles::default();
        let hatch = |tiles: &mut Tiles, distance: i32, angle: i32, user| {
            let fill = Fill {
                angle,
                ..fill(Pattern::Weaving, distance, None)
            };
            tiles.get(&ctx, &fill, 2.5, user)
        };
        // The largest ones: their bytes.
        for drawing in 0..3 {
            tiles.begin_frame();
            let rastered = tiles_rastered();
            let shown = (0..40).map(|n| hatch(&mut tiles, 50 - n, 5, User::Part));
            let shown: Vec<_> = shown.map(|tile| tile.is_ok()).collect();
            let first = shown.iter().position(|shown| !shown).unwrap();
            assert!((12..=20).contains(&first), "{first}");
            assert!(shown[first..].iter().all(|shown| !shown));
            // What the drawing shows already stays, also for a saved distance
            // and angle that come to the same tile.
            assert!(hatch(&mut tiles, 80, 7, User::Part).is_ok());
            assert!(hatch(&mut tiles, 6, 45, User::Object).is_ok());
            let made = if drawing == 0 { first as u64 + 1 } else { 0 };
            assert_eq!(tiles_rastered() - rastered, made);
        }
        // Small ones: their number.
        tiles.begin_frame();
        let shown = |tiles: &mut Tiles, user| {
            let distances = (0..400).map(|n| (5 + n % 20, 20 + 5 * (n / 20)));
            let shown =
                distances.filter(|&(distance, angle)| hatch(tiles, distance, angle, user).is_ok());
            shown.count()
        };
        assert_eq!(shown(&mut tiles, User::Part), MAX_TILES);
        assert_eq!(shown(&mut tiles, User::Object), 2 * MAX_TILES);
    }

    /// A slider can show other patterns in every frame.
    #[test]
    fn tiles_of_past_drawings_make_room_for_others() {
        let ctx = context();
        let mut tiles = Tiles::default();
        for drawing in 0..200 {
            tiles.begin_frame();
            let fill = Fill {
                angle: 5,
                distance: 50 - drawing % 40,
                ..fill(Pattern::Weaving, 50, None)
            };
            assert!(tiles.get(&ctx, &fill, drawing as f32, User::Object).is_ok());
            let bytes: usize = tiles.entries.values().map(|entry| entry.bytes).sum();
            assert!(bytes <= MAX_BYTES + (6 << 20), "{drawing}: {bytes}");
        }
        assert!(tiles.seen.len() == tiles.entries.len());
        assert!(tiles.seen.len() < 40, "{}", tiles.seen.len());
        ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
    }
}
