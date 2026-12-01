// Placement follows DrawImage.java, GeoImage.java, GeoVec2D.java and AlgoImageCorner.java,
// upstream revision 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! Raster assets and the placement of their instances in a construction.

use super::{Construction, Def, Id, Kind, Value};
use crate::algo::transform::{source_of, TransformDef};
use crate::algo::vector::{matrix::Matrix, VectorDef};
use image::{AnimationDecoder as _, ImageDecoder, ImageFormat, ImageReader, Limits};
use std::collections::{hash_map::RandomState, BTreeMap, HashMap, HashSet};
use std::hash::BuildHasher;
use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, Weak};

pub const MAX_ASSET_BYTES: u64 = 16 << 20;
pub const MAX_DIMENSION: u32 = 4096;
const MAX_RASTER_MEMORY: u64 = 128 << 20;

const MAX_ASSET_ENTRIES: usize = 4096;
const MAX_TRANSFORM_DEPTH: usize = 32;
// Charge cumulative input (before inflation or hex parsing) and attempted pixels.
// Failed decodes do not return work to either allowance.
const MAX_ASSET_INPUT: u64 = 64 << 20;
const MAX_DECODE_BYTES: u64 = 128 << 20;
/// The bytes of the pixels of an icon.
const MAX_ICON_PIXELS: u64 = 8 << 20;
static NEXT_ASSET: AtomicU64 = AtomicU64::new(0);

fn digest(bytes: &[u8]) -> u64 {
    static STATE: OnceLock<RandomState> = OnceLock::new();
    STATE.get_or_init(RandomState::new).hash_one(bytes)
}

pub struct RasterAsset {
    id: u64,
    digest: u64,
    bytes: Vec<u8>,
    size: [u32; 2],
    rgba: Vec<u8>,
    decode_bytes: u64,
}

/// By the contents: the id differs between two readings of one picture.
impl std::fmt::Debug for RasterAsset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RasterAsset({:x}, {} bytes, {:?})",
            self.digest,
            self.bytes.len(),
            self.size
        )
    }
}

impl PartialEq for RasterAsset {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id || self.bytes == other.bytes
    }
}

impl Eq for RasterAsset {}

/// A PNG file of opaque pixels, three bytes each.
pub fn encode_png(width: usize, height: usize, rgb: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let size = [u32::try_from(width).ok()?, u32::try_from(height).ok()?];
    let mut encoder = png::Encoder::new(&mut bytes, size[0], size[1]);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgb).ok()?;
    writer.finish().ok()?;
    Some(bytes)
}

impl RasterAsset {
    pub fn decode(bytes: Vec<u8>) -> Result<Self, String> {
        let mut budget = MAX_DECODE_BYTES;
        Self::decode_with_budget(bytes, MAX_RASTER_MEMORY, &mut budget)
    }

    /// Decodes a picture that is drawn small. A large one is refused before
    /// its pixels are read.
    pub fn decode_icon(bytes: Vec<u8>) -> Result<Self, String> {
        let mut budget = MAX_ICON_PIXELS;
        Self::decode_with_budget(bytes, MAX_ICON_PIXELS, &mut budget)
    }

    fn decode_with_budget(
        bytes: Vec<u8>,
        remaining: u64,
        decode_budget: &mut u64,
    ) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_ASSET_BYTES {
            return Err("image asset is too large".into());
        }
        if *decode_budget == 0 || remaining <= Self::source_cost(bytes.len()) {
            return Err("construction image assets exceed the memory or decode limit".into());
        }
        let mut reader = ImageReader::new(Cursor::new(bytes.as_slice()))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_DIMENSION);
        limits.max_image_height = Some(MAX_DIMENSION);
        limits.max_alloc = Some(remaining);
        let initial_decode_budget = *decode_budget;
        let mut reserve = |width, height, native_bytes: u64| {
            if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
                return Err("image dimensions exceed the limit");
            }
            let rgba = u64::from(width) * u64::from(height) * 4;
            if rgba.max(native_bytes) + Self::source_cost(bytes.len()) > remaining {
                return Err("construction image assets exceed the memory limit");
            }
            *decode_budget = decode_budget
                .checked_sub(native_bytes.max(rgba))
                .ok_or("construction image assets exceed the decode limit")?;
            Ok(())
        };
        let pixels = match reader.format() {
            Some(ImageFormat::Gif) => {
                let mut decoder = image::codecs::gif::GifDecoder::new(Cursor::new(&bytes))
                    .map_err(|e| e.to_string())?;
                decoder.set_limits(limits).map_err(|e| e.to_string())?;
                let (w, h) = decoder.dimensions();
                reserve(w, h, decoder.total_bytes())?;
                decoder
                    .into_frames()
                    .next()
                    .ok_or("GIF has no frames")?
                    .map_err(|e| e.to_string())?
                    .into_buffer()
            }
            Some(ImageFormat::Png) => {
                let header = bytes
                    .get(12..25)
                    .filter(|header| &header[..4] == b"IHDR")
                    .ok_or("invalid PNG header")?;
                let w = u32::from_be_bytes(header[4..8].try_into().expect("width field"));
                let h = u32::from_be_bytes(header[8..12].try_into().expect("height field"));
                let native = u64::from(w.min(MAX_DIMENSION))
                    * u64::from(h.min(MAX_DIMENSION))
                    * if header[12] > 8 { 8 } else { 4 };
                reserve(w, h, native)?;
                let mut decoder = png::Decoder::new(Cursor::new(&bytes));
                decoder.set_ignore_text_chunk(true);
                decoder.set_ignore_iccp_chunk(true);
                decoder.set_transformations(png::Transformations::EXPAND);
                let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
                let mut data = vec![0; reader.output_buffer_size().ok_or("invalid PNG size")?];
                let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
                let (w, h) = (info.width, info.height);
                data.truncate(info.buffer_size());
                if info.bit_depth == png::BitDepth::Sixteen {
                    let samples = data.len() / 2;
                    for index in 0..samples {
                        let value = u16::from_be_bytes([data[2 * index], data[2 * index + 1]]);
                        data[index] = ((u32::from(value) + 128) / 257) as u8;
                    }
                    data.truncate(samples);
                }
                if data.capacity() != data.len() {
                    data.shrink_to_fit();
                }
                let bad = "invalid PNG pixels";
                match info.color_type {
                    png::ColorType::Rgba => image::RgbaImage::from_raw(w, h, data).ok_or(bad)?,
                    png::ColorType::Rgb => image::DynamicImage::ImageRgb8(
                        image::RgbImage::from_raw(w, h, data).ok_or(bad)?,
                    )
                    .into_rgba8(),
                    png::ColorType::Grayscale => image::DynamicImage::ImageLuma8(
                        image::GrayImage::from_raw(w, h, data).ok_or(bad)?,
                    )
                    .into_rgba8(),
                    png::ColorType::GrayscaleAlpha => image::DynamicImage::ImageLumaA8(
                        image::GrayAlphaImage::from_raw(w, h, data).ok_or(bad)?,
                    )
                    .into_rgba8(),
                    png::ColorType::Indexed => return Err(bad.into()),
                }
            }
            Some(ImageFormat::Jpeg) => {
                reader.limits(limits);
                let decoder = reader.into_decoder().map_err(|e| e.to_string())?;
                let (w, h) = decoder.dimensions();
                reserve(w, h, decoder.total_bytes())?;
                image::DynamicImage::from_decoder(decoder)
                    .map_err(|e| e.to_string())?
                    .into_rgba8()
            }
            _ => return Err("expected a PNG, JPEG or GIF image asset".into()),
        };
        let size = [pixels.width(), pixels.height()];
        Ok(Self {
            id: NEXT_ASSET.fetch_add(1, Ordering::Relaxed),
            digest: digest(&bytes),
            bytes,
            size,
            rgba: pixels.into_raw(),
            decode_bytes: initial_decode_budget - *decode_budget,
        })
    }

    /// Check the reader's combined raster allowances in the order it will
    /// load the archive entries. The assets have already been decoded.
    pub fn check_archive_budget<'a>(
        entries: impl IntoIterator<Item = (&'a str, &'a Self)>,
    ) -> Result<(), &'static str> {
        let mut remaining = MAX_RASTER_MEMORY;
        let mut decode_budget = MAX_DECODE_BYTES;
        let mut contents = HashMap::<u64, Vec<&Self>>::new();
        for (name, asset) in entries {
            let stored = Self::source_cost(name.len() + asset.bytes.len());
            let bucket = contents.entry(asset.digest).or_default();
            if bucket.contains(&asset) {
                remaining = remaining
                    .checked_sub(stored)
                    .ok_or("construction image assets exceed the memory limit")?;
                continue;
            }
            if stored + asset.decode_bytes > remaining {
                return Err("construction image assets exceed the memory limit");
            }
            decode_budget = decode_budget
                .checked_sub(asset.decode_bytes)
                .ok_or("construction image assets exceed the decode limit")?;
            remaining -= stored + asset.rgba.len() as u64;
            bucket.push(asset);
        }
        Ok(())
    }

    // Original bytes and one serialized copy for a save or conversion.
    fn source_cost(bytes: usize) -> u64 {
        3 * bytes as u64
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageCorner<T = Id> {
    Coordinates([f64; 2]),
    Point(T),
}

/// Lower-left, lower-right and upper-left corners; centered images use
/// the first field for the center.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImagePlacement<T = Id> {
    Screen([f64; 2]),
    World {
        corners: [Option<ImageCorner<T>>; 3],
        centered: bool,
        screen_coords: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageStyle {
    pub background: bool,
    pub interpolate: bool,
    pub alpha: f32,
    /// Source pixel rectangle (x, y, width, height), from the upper-left.
    pub crop: Option<[f64; 4]>,
}

impl Default for ImageStyle {
    fn default() -> Self {
        Self {
            background: false,
            interpolate: true,
            alpha: 1.0,
            crop: None,
        }
    }
}

pub struct RasterImage {
    pub asset: Arc<RasterAsset>,
    pub name: Arc<str>,
    pub placement: ImagePlacement,
    pub style: ImageStyle,
}

/// A copy of an image whose corners an algorithm maps (`GeoImage.mirror`,
/// `rotate`, `dilate`, `translate`, `matrixTransform`): a dilation, a
/// rotation or a mirror in a point or a line, a translation, or a matrix.
#[derive(Clone, Copy)]
enum ImageTransform {
    Map(TransformDef),
    Translate { source: Id, by: Id },
    Matrix { source: Id, matrix: Id },
}

impl ImageTransform {
    fn of(def: Def) -> Option<Self> {
        match def {
            Def::Transform(
                d @ (TransformDef::Dilate {
                    kind: Kind::Image, ..
                }
                | TransformDef::Rotate {
                    kind: Kind::Image, ..
                }
                | TransformDef::MirrorPoint {
                    kind: Kind::Image, ..
                }
                | TransformDef::MirrorLine {
                    kind: Kind::Image, ..
                }),
            ) => Some(Self::Map(d)),
            Def::Vector(VectorDef::Translate {
                kind: Kind::Image,
                src,
                by,
            }) => Some(Self::Translate { source: src, by }),
            Def::Vector(VectorDef::ApplyMatrix {
                kind: Kind::Image,
                src,
                matrix,
            }) => Some(Self::Matrix {
                source: src,
                matrix,
            }),
            _ => None,
        }
    }

    fn source(self) -> Id {
        match self {
            Self::Map(def) => source_of(&def),
            Self::Translate { source, .. } | Self::Matrix { source, .. } => source,
        }
    }
}

/// Lower left, lower right and upper left. A projective map can leave a
/// finite anchor visible to a corner command while another is at infinity.
struct ImageFrame {
    anchors: [[f64; 2]; 3],
    defined: bool,
}

impl ImageFrame {
    fn from_axes(a: [f64; 2], right: [f64; 2], up: [f64; 2]) -> Self {
        Self {
            anchors: [
                a,
                [a[0] + right[0], a[1] + right[1]],
                [a[0] + up[0], a[1] + up[1]],
            ],
            defined: true,
        }
    }

    fn map(self, transform: impl FnMut([f64; 2]) -> [f64; 2]) -> Self {
        let anchors = self.anchors.map(transform);
        // The raster takes its defined state from its placement points.
        // Infinite coordinates can be defined. NaN indicates an undefined anchor.
        let defined = anchors.iter().flatten().all(|v| !v.is_nan());
        Self { anchors, defined }
    }

    fn quad(&self) -> [[f64; 2]; 4] {
        let [a, b, d] = self.anchors;
        [d, [d[0] + b[0] - a[0], d[1] + b[1] - a[1]], b, a]
    }
}

impl RasterImage {
    pub fn source_rect(&self) -> Option<[f64; 4]> {
        let [w, h] = self.asset.size().map(f64::from);
        let Some([x, y, width, height]) = self.style.crop.filter(|_| !self.placement.is_screen())
        else {
            return Some([0.0, 0.0, w, h]);
        };
        let [x, y, width, height] = [x, y, width, height].map(f64::trunc);
        let [x0, y0] = [x.clamp(0.0, w), y.clamp(0.0, h)];
        let [x1, y1] = [(x + width).clamp(0.0, w), (y + height).clamp(0.0, h)];
        (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
    }
}

pub(super) struct Images {
    pub(super) assets: HashMap<Arc<str>, (usize, Arc<RasterAsset>)>,
    contents: HashMap<u64, Vec<Weak<RasterAsset>>>,
    bad_contents: HashMap<u64, String>,
    next: usize,
    bytes: u64,
    input_budget: u64,
    attempts: usize,
    decode_budget: u64,
    pub(super) instances: BTreeMap<Id, RasterImage>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            assets: HashMap::new(),
            contents: HashMap::new(),
            bad_contents: HashMap::new(),
            next: 0,
            bytes: 0,
            input_budget: MAX_ASSET_INPUT,
            attempts: MAX_ASSET_ENTRIES,
            decode_budget: MAX_DECODE_BYTES,
            instances: BTreeMap::new(),
        }
    }
}

impl Images {
    pub(super) fn asset_count(&self) -> usize {
        self.next
    }

    pub(super) fn discard_since(&mut self, objects: usize, assets: usize) {
        self.instances.split_off(&Id(objects));
        if self.next != assets {
            self.assets.retain(|_, (i, _)| *i < assets);
            self.next = assets;
            self.refresh_accounting();
        }
    }

    fn refresh_accounting(&mut self) {
        self.contents.clear();
        self.bytes = 0;
        for (name, (_, asset)) in &self.assets {
            let key = asset.digest;
            let bucket = self.contents.entry(key).or_default();
            if !bucket.iter().any(|old| old.as_ptr() == Arc::as_ptr(asset)) {
                self.bytes += asset.rgba.len() as u64;
                bucket.push(Arc::downgrade(asset));
            }
            self.bytes += RasterAsset::source_cost(asset.bytes.len() + name.len());
        }
    }
}

impl Construction {
    pub(super) fn register_transformed_image(&mut self, id: Id, def: Def) {
        let Some(transform) = ImageTransform::of(def) else {
            return;
        };
        let Some(image) = self.image(transform.source()) else {
            return;
        };
        let placement = if image.placement.is_screen() {
            image.placement
        } else {
            ImagePlacement::World {
                corners: [None; 3],
                centered: false,
                screen_coords: false,
            }
        };
        self.images.instances.insert(
            id,
            RasterImage {
                asset: image.asset.clone(),
                name: image.name.clone(),
                placement,
                style: image.style,
            },
        );
    }

    pub(crate) fn transformed_image_value(&self, def: Def) -> Option<Value> {
        let transform = ImageTransform::of(def)?;
        let [_, _, _, _, xs, ys] = self.locus_view().unwrap_or(super::locus::HEADLESS_VIEW);
        self.transformed_image_frame(transform, [xs, ys], MAX_TRANSFORM_DEPTH)?
            .defined
            .then_some(Value::Image)
    }

    fn transformed_image_frame(
        &self,
        transform: ImageTransform,
        scale: [f64; 2],
        depth: usize,
    ) -> Option<ImageFrame> {
        let source = transform.source();
        let mut frame = self.image_frame(source, scale, depth.checked_sub(1)?)?;
        if !frame.defined {
            return Some(frame);
        }
        let screen = self.image(source)?.placement.is_screen();
        match transform {
            ImageTransform::Map(def) if !screen => {
                let map = def.map(self)?;
                frame = frame.map(|[x, y]| {
                    let (x, y) = map.point(x, y);
                    [x, y]
                });
            }
            ImageTransform::Translate { by, .. } if !screen => match self.value(by) {
                Value::Vector { x: dx, y: dy } => frame = frame.map(|[x, y]| [x + dx, y + dy]),
                _ => return None,
            },
            ImageTransform::Matrix { matrix, .. } => {
                if let Some(map) = self.elements(matrix).and_then(Matrix::read) {
                    if !screen {
                        frame = frame.map(|[x, y]| {
                            let (x, y, w) = map.curve_coordinates((x, y), 1.0);
                            [x / w, y / w]
                        });
                    }
                } else {
                    frame.defined = false;
                }
            }
            // a screen image keeps its place (`initTransformPoints`)
            ImageTransform::Map(_) | ImageTransform::Translate { .. } => {}
        }
        Some(frame)
    }

    /// Charge the declared compressed raster size before allocating its bytes.
    pub fn reserve_image_input(&mut self, bytes: u64) -> Result<(), String> {
        if bytes > MAX_ASSET_BYTES {
            return Err("image asset is too large".into());
        }
        self.images.attempts = self
            .images
            .attempts
            .checked_sub(1)
            .ok_or("too many image asset declarations")?;
        let budget = &mut self.images.input_budget;
        *budget = budget
            .checked_sub(bytes.max(1))
            .ok_or("construction image assets exceed the input limit")?;
        Ok(())
    }

    /// Register bytes already charged to the input allowance. The return is
    /// empty when the name and contents were already registered.
    pub fn decode_image_asset(
        &mut self,
        name: Arc<str>,
        bytes: Vec<u8>,
    ) -> Result<Option<Arc<RasterAsset>>, String> {
        if let Some((_, previous)) = self.images.assets.get(&name) {
            return if previous.bytes == bytes {
                Ok(None)
            } else {
                Err("image asset name is already in use".into())
            };
        }
        if self.images.assets.len() >= MAX_ASSET_ENTRIES {
            return Err("too many image assets in construction".into());
        }
        let remaining = (MAX_RASTER_MEMORY - self.images.bytes)
            .checked_sub(RasterAsset::source_cost(name.len()))
            .ok_or("construction image assets exceed the memory limit")?;
        let key = digest(&bytes);
        let shared = self.images.contents.get(&key).and_then(|assets| {
            assets
                .iter()
                .filter_map(Weak::upgrade)
                .find(|asset| asset.bytes == bytes)
        });
        let asset = if let Some(asset) = shared {
            asset
        } else {
            if let Some(error) = self.images.bad_contents.get(&key) {
                return Err(error.clone());
            }
            let work = self.images.decode_budget;
            match RasterAsset::decode_with_budget(bytes, remaining, &mut self.images.decode_budget)
            {
                Ok(asset) => Arc::new(asset),
                Err(error) => {
                    if self.images.decode_budget != work {
                        self.images.bad_contents.insert(key, error.clone());
                    }
                    return Err(error);
                }
            }
        };
        self.register_image_asset(name, asset.clone())?;
        Ok(Some(asset))
    }

    pub fn register_image_asset(
        &mut self,
        name: Arc<str>,
        asset: Arc<RasterAsset>,
    ) -> Result<(), String> {
        if let Some((_, previous)) = self.images.assets.get(&name) {
            return if previous == &asset {
                Ok(())
            } else {
                Err("image asset name is already in use".into())
            };
        }
        if self.images.assets.len() >= MAX_ASSET_ENTRIES {
            return Err("too many image assets in construction".into());
        }
        let key = asset.digest;
        let bucket = self.images.contents.entry(key).or_default();
        let shared = bucket
            .iter()
            .filter_map(Weak::upgrade)
            .find(|old| **old == *asset);
        let mut bytes = RasterAsset::source_cost(asset.bytes.len() + name.len());
        if shared.is_none() {
            bytes += asset.rgba.len() as u64;
        }
        if self.images.bytes + bytes > MAX_RASTER_MEMORY {
            return Err("construction image assets exceed the memory limit".into());
        }
        let asset = shared.unwrap_or_else(|| {
            bucket.push(Arc::downgrade(&asset));
            asset
        });
        self.images.bytes += bytes;
        let index = self.images.next;
        self.images.next += 1;
        self.images.assets.insert(name, (index, asset));
        Ok(())
    }

    /// The asset registered under `name`.
    pub fn image_asset(&self, name: &str) -> Option<&Arc<RasterAsset>> {
        self.images.assets.get(name).map(|(_, asset)| asset)
    }

    /// Release sources that have no instance in this construction and fill
    /// no object.
    pub fn prune_image_assets(&mut self) {
        let images = &mut self.images;
        images.bad_contents.clear();
        if images.assets.is_empty() {
            return;
        }
        let fills = self
            .appearances
            .values()
            .filter_map(|appearance| appearance.fill.as_ref()?.image.as_deref());
        let live: HashSet<&str> = images
            .instances
            .values()
            .map(|image| &*image.name)
            .chain(fills)
            .collect();
        let before = images.assets.len();
        images.assets.retain(|name, _| live.contains(&**name));
        if images.assets.len() != before {
            images.refresh_accounting();
        }
    }

    pub fn image_asset_count(&self) -> usize {
        self.images.assets.len()
    }

    pub fn has_image_asset(&self, name: &str) -> bool {
        self.images.assets.contains_key(name)
    }

    pub fn add_image(
        &mut self,
        label: &str,
        name: &str,
        mut placement: ImagePlacement,
        style: ImageStyle,
    ) -> Result<Id, String> {
        let (name, (_, asset)) = self
            .images
            .assets
            .get_key_value(name)
            .ok_or("missing image asset")?;
        let (name, asset) = (name.clone(), asset.clone());
        let mut parents = [Id(0); 3];
        let mut count = 0;
        let coordinate = |coords: [f64; 2]| {
            if coords.into_iter().all(f64::is_finite) {
                Ok(())
            } else {
                Err("image coordinates must be finite")
            }
        };
        if let ImagePlacement::World {
            corners,
            centered,
            screen_coords,
        } = &mut placement
        {
            if corners[0].is_none() || *centered || *screen_coords {
                corners[1..].fill(None);
            }
        }
        match placement {
            ImagePlacement::Screen(coords) => coordinate(coords)?,
            ImagePlacement::World { corners, .. } => {
                for corner in corners.into_iter().flatten() {
                    match corner {
                        ImageCorner::Coordinates(coords) => coordinate(coords)?,
                        ImageCorner::Point(id) => {
                            parents[count] = id;
                            count += 1;
                        }
                    }
                }
            }
        }
        if !(0.0..=1.0).contains(&style.alpha)
            || style
                .crop
                .is_some_and(|r| !r.into_iter().all(f64::is_finite))
        {
            return Err("invalid image style".into());
        }
        let id = self
            .add_with_list(label, &parents[..count], Def::Image)
            .map_err(|e| e.to_string())?;
        self.images.instances.insert(
            id,
            RasterImage {
                asset,
                name,
                placement,
                style,
            },
        );
        Ok(id)
    }

    pub fn image(&self, id: Id) -> Option<&RasterImage> {
        self.images.instances.get(&id)
    }

    pub fn images(&self) -> impl ExactSizeIterator<Item = (Id, &RasterImage)> {
        self.images.instances.iter().map(|(&id, image)| (id, image))
    }

    /// Corners in texture order (top-left clockwise) and in the requested
    /// screen or world coordinates. The view scale is needed only when
    /// the image has fewer than two world anchors.
    pub fn image_quad(&self, id: Id, scale: f64) -> Option<[[f64; 2]; 4]> {
        self.image_quad_with_scales(id, scale, scale)
    }

    pub fn image_quad_with_scales(
        &self,
        id: Id,
        xscale: f64,
        yscale: f64,
    ) -> Option<[[f64; 2]; 4]> {
        let frame = self.image_frame(id, [xscale, yscale], MAX_TRANSFORM_DEPTH)?;
        let [a, b, d] = frame.anchors;
        let right = delta(b, a);
        let up = delta(d, a);
        let area = right[0] * up[1] - right[1] * up[0];
        (frame.defined && area.is_finite() && area != 0.0).then(|| frame.quad())
    }

    pub(crate) fn image_vertex(&self, id: Id, index: i32) -> Option<Value> {
        let image = self.image(id)?;
        if image.placement.is_screen() {
            return None;
        }
        let i = match index {
            1..=4 => 4 - index as usize,
            _ => return None,
        };
        // A translated centred image keeps only its centre
        // (`initTransformPointForCenter`): its other corners are new
        // points without coordinates.
        if index != 1 && self.translated_centred(id) {
            return None;
        }
        let [_, _, _, _, xs, ys] = self.locus_view().unwrap_or(super::locus::HEADLESS_VIEW);
        let [x, y] = self.image_frame(id, [xs, ys], MAX_TRANSFORM_DEPTH)?.quad()[i];
        (x.is_finite() && y.is_finite()).then_some(Value::Point { x, y })
    }

    /// Whether `id` is the translation of a centred image, or of such a
    /// translation (`GeoImage.translate` keeps it centred).
    fn translated_centred(&self, mut id: Id) -> bool {
        let mut translated = false;
        for _ in 0..MAX_TRANSFORM_DEPTH {
            match ImageTransform::of(self.def(id)) {
                Some(ImageTransform::Translate { source, .. }) => {
                    translated = true;
                    id = source;
                }
                Some(_) => return false,
                None => {
                    return translated
                        && matches!(
                            self.image(id).map(|image| image.placement),
                            Some(ImagePlacement::World { centered: true, .. })
                        )
                }
            }
        }
        false
    }

    fn image_frame(&self, id: Id, [xscale, yscale]: [f64; 2], depth: usize) -> Option<ImageFrame> {
        if let Some(transform) = ImageTransform::of(self.def(id)) {
            return self.transformed_image_frame(transform, [xscale, yscale], depth);
        }
        let image = self.image(id)?;
        let [width, height] = image.asset.size.map(f64::from);
        let resolve = |corner: ImageCorner| match corner {
            ImageCorner::Coordinates(coords) => Some(coords),
            ImageCorner::Point(p) => match self.value(p) {
                Value::Point { x, y } => Some([x, y]),
                _ => None,
            },
        };
        let (a, right, up) = match image.placement {
            ImagePlacement::Screen(a) => (a, [width, 0.0], [0.0, -height]),
            ImagePlacement::World {
                corners,
                centered,
                screen_coords,
            } => {
                let [a, b, d] = corners;
                let mut a = a.map_or(Some([0.0, 0.0]), resolve)?;
                if screen_coords {
                    a = a.map(|coordinate| f64::from(coordinate as i32));
                    return Some(ImageFrame::from_axes(a, [width, 0.0], [0.0, -height]));
                }
                let (right, up) = match (b, d) {
                    (Some(b), Some(d)) => {
                        return Some(ImageFrame {
                            anchors: [a, resolve(b)?, resolve(d)?],
                            defined: true,
                        })
                    }
                    (Some(b), None) => {
                        let r = delta(resolve(b)?, a);
                        (r, [-r[1] * height / width, r[0] * height / width])
                    }
                    (None, Some(d)) => {
                        let u = delta(resolve(d)?, a);
                        ([u[1] * width / height, -u[0] * width / height], u)
                    }
                    (None, None) => ([width / xscale, 0.0], [0.0, height / yscale]),
                };
                if centered {
                    a[0] -= right[0] * 0.5;
                    a[1] -= up[1] * 0.5;
                }
                (a, right, up)
            }
        };
        Some(ImageFrame::from_axes(a, right, up))
    }
}

impl<T> ImagePlacement<T> {
    pub fn is_screen(&self) -> bool {
        matches!(
            self,
            Self::Screen(_)
                | Self::World {
                    screen_coords: true,
                    ..
                }
        )
    }
}

fn delta(to: [f64; 2], from: [f64; 2]) -> [f64; 2] {
    [to[0] - from[0], to[1] - from[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `GeoImage.mirror`, `rotate` and `translate` map the corners of a
    /// world image and leave a screen image in its place.
    #[test]
    fn images_are_mirrored_rotated_and_translated() {
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 12, 8);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0; 12 * 8 * 3])
            .unwrap();
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let name = format!("_{}", hex(b"sample.png"));
        let script = format!(
            "$imageAsset({name}, _{})\nA = (2, 3)\nB = (5, 3)\nO = (0, 0)\nl: y = 0\n\
             u = Vector((1, 1))\n\
             im = $image({name}, 1, false, true, _, world(false, false, point(_{}), point(_{}), _))\n\
             fixed = $image({name}, 1, false, true, _, screen(12, 18))\n\
             a = Reflect(im, O)\nb = Reflect(im, l)\nc = Rotate(im, 90°, A)\n\
             d = Translate(im, u)\ne = Translate(fixed, u)\nf = Mirror(fixed, O)\n\
             P = Corner(a, 1)\nQ = Corner(b, 3)\nR = Corner(c, 2)\nS = Corner(d, 1)\n\
             T = Corner(e, 1)",
            hex(&png),
            hex(b"A"),
            hex(b"B"),
        );
        let mut c = crate::script::load(&script).unwrap();
        for label in ["a", "b", "c", "d", "e", "f"] {
            assert_eq!(c.kind(c.id(label).unwrap()), Kind::Image, "{label}");
        }
        let near = |c: &Construction, label, x: f64, y: f64| {
            let (px, py) = c.point(c.id(label).unwrap()).unwrap();
            assert!(
                (px - x).abs() < 1e-9 && (py - y).abs() < 1e-9,
                "{label}: {px}, {py}"
            );
        };
        near(&c, "P", -2.0, -3.0);
        near(&c, "Q", 5.0, -5.0);
        near(&c, "R", 2.0, 6.0);
        near(&c, "S", 3.0, 4.0);
        // a screen image has no corners in the plane
        assert!(!c.value(c.id("T").unwrap()).is_defined());
        // the images follow the corners of the source
        c.move_point(c.id("A").unwrap(), 1.0, 3.0).unwrap();
        near(&c, "S", 2.0, 4.0);
        // no inversion of an image
        assert!(crate::script::exec(&mut c, "g = Reflect(im, Circle(O, 1))").is_err());
    }

    #[test]
    fn archive_budget_charges_decode_work_once_per_raster() {
        // Model two high-precision rasters whose decoded RGBA buffers fit
        // together, but whose native decode buffers exceed the work allowance.
        let raster = |id| RasterAsset {
            id,
            digest: id,
            bytes: vec![id as u8],
            size: [4096, 2112],
            rgba: vec![0; 33 << 20],
            decode_bytes: 66 << 20,
        };
        let first = raster(1);
        let second = raster(2);
        assert_eq!(
            RasterAsset::check_archive_budget([("first.png", &first), ("second.png", &second)]),
            Err("construction image assets exceed the decode limit")
        );
        assert!(
            RasterAsset::check_archive_budget([("first.png", &first), ("alias.png", &first)])
                .is_ok()
        );
    }

    #[test]
    fn png_dimensions_are_charged_before_reading_image_data() {
        // Only write IHDR. A decode that reads any pixels would report
        // a truncated image instead of the budget diagnostic.
        let mut header = Vec::new();
        let mut encoder = png::Encoder::new(&mut header, 4096, 4096);
        encoder.set_color(png::ColorType::Rgba);
        let writer = encoder.write_header().unwrap();
        // PNG's writer may append IEND on drop.
        drop(writer);
        let mut work = MAX_DECODE_BYTES;
        let err = RasterAsset::decode_with_budget(header.clone(), 32 << 20, &mut work).unwrap_err();
        assert!(err.contains("memory limit"), "{err}");
        assert_eq!(work, MAX_DECODE_BYTES);
        work = 32 << 20;
        let err =
            RasterAsset::decode_with_budget(header, MAX_RASTER_MEMORY, &mut work).unwrap_err();
        assert!(err.contains("decode limit"), "{err}");
    }
}
