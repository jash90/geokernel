use image::{Rgba, RgbaImage};

pub(super) struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    rows: &'a [u8],
    stride: usize,
}

impl<'a> Picture<'a> {
    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        // ImageIO recognizes type 0 with a fixed header of zero. Compare
        // the entire payload size because the header has no magic bytes.
        let mut rows = bytes.strip_prefix(&[0, 0])?;
        let width = integer(&mut rows)?;
        let height = integer(&mut rows)?;
        let stride = width.div_ceil(8) as usize;
        if width == 0 || height == 0 || stride.checked_mul(height as usize)? != rows.len() {
            return None;
        }
        Some(Self {
            width,
            height,
            rows,
            stride,
        })
    }

    pub fn into_rgba(self) -> RgbaImage {
        RgbaImage::from_fn(self.width, self.height, |x, y| {
            let byte = self.rows[y as usize * self.stride + x as usize / 8];
            let channel = if byte & (0x80 >> (x % 8)) == 0 {
                0
            } else {
                255
            };
            Rgba([channel, channel, channel, 255])
        })
    }
}

fn integer(bytes: &mut &[u8]) -> Option<u32> {
    let mut value = 0u32;
    for _ in 0..5 {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value = value.checked_mul(128)? + u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}
