//! The icons of custom tools: the pictures of a file, scaled down once.

use eframe::egui::{
    pos2, Color32, ColorImage, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions,
};
use geo_kernel::kernel::image::RasterAsset;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The longer side of a scaled picture, in pixels.
const SIDE: usize = 64;
/// The pictures one frame reads; the others wait for the next frame.
const PER_FRAME: usize = 4;

struct Entry {
    /// Keeps the address of the bytes taken.
    bytes: Arc<[u8]>,
    /// `None` for what is no picture.
    texture: Option<TextureHandle>,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<usize, Entry>,
    frame: u64,
    read: usize,
}

/// Draws the icon into the square around `c`. Returns whether there is one.
pub(crate) fn paint(painter: &Painter, icon: &Arc<[u8]>, c: Pos2, half: f32) -> bool {
    if icon.is_empty() {
        return false;
    }
    let ctx = painter.ctx();
    let id = Id::unique("icons of custom tools");
    let cache = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(id)
            .clone()
    });
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    let key = icon.as_ptr() as usize;
    let known = cache
        .entries
        .get(&key)
        .is_some_and(|entry| Arc::ptr_eq(&entry.bytes, icon));
    if !known {
        let frame = ctx.cumulative_frame_nr();
        if cache.frame != frame {
            (cache.frame, cache.read) = (frame, 0);
        }
        if cache.read == PER_FRAME {
            ctx.request_repaint();
            return false;
        }
        cache.read += 1;
        // the icons of tools that are gone
        cache
            .entries
            .retain(|_, entry| Arc::strong_count(&entry.bytes) > 1);
        let texture = scaled(icon)
            .map(|image| ctx.load_texture("icon of a custom tool", image, TextureOptions::LINEAR));
        let bytes = icon.clone();
        cache.entries.insert(key, Entry { bytes, texture });
    }
    let texture = cache.entries.get(&key).and_then(|e| e.texture.as_ref());
    let Some(texture) = texture else {
        return false;
    };
    let size = texture.size_vec2();
    let size = size * (2.0 * half / size.max_elem());
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let rect = Rect::from_center_size(c, size);
    painter.image(texture.id(), rect, whole, Color32::WHITE);
    true
}

/// The picture, each pixel the mean of the ones it stands for.
fn scaled(bytes: &[u8]) -> Option<ColorImage> {
    let picture = RasterAsset::decode_icon(bytes.to_vec()).ok()?;
    let [width, height] = picture.size().map(|n| n as usize);
    let rgba = picture.rgba();
    let long = width.max(height).max(1);
    let to = |side: usize| match long > SIDE {
        true => (side * SIDE / long).max(1),
        false => side,
    };
    let (w, h) = (to(width), to(height));
    if w == 0 || h == 0 || rgba.len() < 4 * width * height {
        return None;
    }
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        let rows = y * height / h..((y + 1) * height / h).max(y * height / h + 1);
        for x in 0..w {
            let columns = x * width / w..((x + 1) * width / w).max(x * width / w + 1);
            // colours count as much as they cover
            let mut sum = [0u64; 4];
            for row in rows.clone() {
                for column in columns.clone() {
                    let at = 4 * (row * width + column);
                    let alpha = u64::from(rgba[at + 3]);
                    for channel in 0..3 {
                        sum[channel] += u64::from(rgba[at + channel]) * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            let count = (rows.len() * columns.len()) as u64;
            let mean = |channel: usize| (sum[channel] / sum[3].max(1)) as u8;
            let alpha = (sum[3] / count) as u8;
            pixels.push(Color32::from_rgba_unmultiplied(
                mean(0),
                mean(1),
                mean(2),
                alpha,
            ));
        }
    }
    Some(ColorImage::new([w, h], pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba(color));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn pictures_are_scaled_down_and_never_up() {
        let image = scaled(&png(300, 100, [200, 10, 20, 255])).unwrap();
        assert_eq!(image.size, [64, 21]);
        assert!(image
            .pixels
            .iter()
            .all(|p| *p == Color32::from_rgb(200, 10, 20)));
        assert_eq!(scaled(&png(8, 5, [0, 0, 0, 0])).unwrap().size, [8, 5]);
        assert_eq!(scaled(&png(1000, 1, [0, 0, 0, 9])).unwrap().size, [64, 1]);
        assert_eq!(scaled(&png(65, 64, [9, 9, 9, 99])).unwrap().size, [64, 63]);
    }

    #[test]
    fn what_is_no_picture_has_no_icon() {
        assert!(scaled(b"").is_none());
        assert!(scaled(b"GIF89a").is_none());
        assert!(scaled(&png(8, 8, [1, 2, 3, 4])[..40]).is_none());
        // too many pixels
        assert!(scaled(&png(2000, 2000, [1, 2, 3, 4])).is_none());
    }
}
