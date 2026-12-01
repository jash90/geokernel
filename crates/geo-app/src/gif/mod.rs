//! An animated GIF (GIF89a), written one frame at a time: what is in memory
//! is one frame. The blocks are those the reference writes
//! (`AnimatedGifEncoder`): a global palette with the first frame, a local
//! one with every other, no transparency, the loop block on request.

mod lzw;
mod palette;

use palette::Palette;
use std::io::{self, Write};

/// An RGB image, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 3]>,
}

pub struct Encoder<W: Write> {
    out: W,
    width: u16,
    height: u16,
    /// Hundredths of a second.
    delay: u16,
    repeat: bool,
    started: bool,
    finished: bool,
    palette: Palette,
    indices: Vec<u8>,
    lzw: lzw::Encoder,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

impl<W: Write> Encoder<W> {
    /// Frames of `width` by `height` pixels, `delay` milliseconds each.
    pub fn new(out: W, width: usize, height: usize, delay: u32, repeat: bool) -> io::Result<Self> {
        let side = |side: usize| {
            u16::try_from(side)
                .ok()
                .filter(|&side| side > 0)
                .ok_or_else(|| invalid("the frame has no valid size"))
        };
        // `Math.round(ms / 10.0f)`
        let delay = (u64::from(delay) + 5) / 10;
        Ok(Self {
            out,
            width: side(width)?,
            height: side(height)?,
            delay: u16::try_from(delay).unwrap_or(u16::MAX),
            repeat,
            started: false,
            finished: false,
            palette: Palette::default(),
            indices: Vec::new(),
            lzw: lzw::Encoder::default(),
        })
    }

    /// Writes one frame.
    pub fn add(&mut self, frame: &Frame) -> io::Result<()> {
        let (width, height) = (usize::from(self.width), usize::from(self.height));
        if (frame.width, frame.height) != (width, height) || frame.pixels.len() != width * height {
            return Err(invalid("the frames differ in size"));
        }
        self.palette.index(&frame.pixels, &mut self.indices);
        let first = !std::mem::replace(&mut self.started, true);
        if first {
            self.out.write_all(b"GIF89a")?;
            self.size()?;
            // a global palette of 256 colours at 8 bits
            self.out.write_all(&[0xf7, 0, 0])?;
            self.out.write_all(&self.palette.table())?;
            if self.repeat {
                self.out
                    .write_all(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0")?;
            }
        }
        self.out.write_all(&[0x21, 0xf9, 4, 0])?;
        self.out.write_all(&self.delay.to_le_bytes())?;
        self.out.write_all(&[0, 0])?;
        self.out.write_all(&[0x2c, 0, 0, 0, 0])?;
        self.size()?;
        if first {
            self.out.write_all(&[0])?;
        } else {
            self.out.write_all(&[0x87])?;
            self.out.write_all(&self.palette.table())?;
        }
        self.lzw.write(&self.indices, &mut self.out)
    }

    fn size(&mut self) -> io::Result<()> {
        self.out.write_all(&self.width.to_le_bytes())?;
        self.out.write_all(&self.height.to_le_bytes())
    }

    /// Ends the file.
    pub fn finish(&mut self) -> io::Result<()> {
        if !self.started {
            return Err(invalid("there is no frame"));
        }
        if !std::mem::replace(&mut self.finished, true) {
            self.out.write_all(&[0x3b])?;
        }
        self.out.flush()
    }

    #[cfg(test)]
    pub fn into_inner(self) -> W {
        self.out
    }
}

#[cfg(test)]
pub(crate) mod tests;
