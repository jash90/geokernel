//! The compression of a GIF image: LZW with codes of 9 to 12 bits.

use std::io::{self, Write};

const CLEAR: u16 = 256;
const END: u16 = 257;
const FIRST: u16 = 258;
const MAX_CODES: u16 = 4096;
/// A power of two well above the number of codes.
const SLOTS: usize = 1 << 14;
const EMPTY: u32 = u32::MAX;

/// The dictionary and the output buffer, kept from frame to frame.
pub(super) struct Encoder {
    /// The string a slot holds, as its prefix code and its last byte.
    keys: Vec<u32>,
    codes: Vec<u16>,
    block: Vec<u8>,
    bits: u32,
    bit_count: u32,
}

impl Default for Encoder {
    fn default() -> Self {
        Self {
            keys: vec![EMPTY; SLOTS],
            codes: vec![0; SLOTS],
            block: Vec::with_capacity(256),
            bits: 0,
            bit_count: 0,
        }
    }
}

impl Encoder {
    pub(super) fn write(&mut self, indices: &[u8], out: &mut impl Write) -> io::Result<()> {
        out.write_all(&[8])?;
        self.block.clear();
        (self.bits, self.bit_count) = (0, 0);
        self.keys.fill(EMPTY);
        let mut next = FIRST;
        let mut size = 9;
        self.code(CLEAR, size, out)?;
        let mut indices = indices.iter();
        if let Some(&first) = indices.next() {
            let mut prefix = u16::from(first);
            for &index in indices {
                let key = u32::from(prefix) << 8 | u32::from(index);
                let slot = self.slot(key);
                if self.keys[slot] == key {
                    prefix = self.codes[slot];
                    continue;
                }
                self.code(prefix, size, out)?;
                prefix = u16::from(index);
                if next < MAX_CODES {
                    self.keys[slot] = key;
                    self.codes[slot] = next;
                    // the reader adds its codes one step behind
                    if next == 1 << size && size < 12 {
                        size += 1;
                    }
                    next += 1;
                } else {
                    self.code(CLEAR, size, out)?;
                    self.keys.fill(EMPTY);
                    next = FIRST;
                    size = 9;
                }
            }
            self.code(prefix, size, out)?;
            if next == 1 << size && size < 12 {
                size += 1;
            }
        }
        self.code(END, size, out)?;
        while self.bit_count > 0 {
            self.byte(out)?;
        }
        self.flush(out)?;
        out.write_all(&[0])
    }

    fn slot(&self, key: u32) -> usize {
        let mut slot = (key.wrapping_mul(0x9E37_79B1) >> 18) as usize & (SLOTS - 1);
        while self.keys[slot] != EMPTY && self.keys[slot] != key {
            slot = (slot + 1) & (SLOTS - 1);
        }
        slot
    }

    fn code(&mut self, code: u16, size: u32, out: &mut impl Write) -> io::Result<()> {
        self.bits |= u32::from(code) << self.bit_count;
        self.bit_count += size;
        while self.bit_count >= 8 {
            self.byte(out)?;
        }
        Ok(())
    }

    fn byte(&mut self, out: &mut impl Write) -> io::Result<()> {
        self.block.push(self.bits as u8);
        self.bits >>= 8;
        self.bit_count = self.bit_count.saturating_sub(8);
        if self.block.len() == 255 {
            self.flush(out)?;
        }
        Ok(())
    }

    fn flush(&mut self, out: &mut impl Write) -> io::Result<()> {
        if !self.block.is_empty() {
            out.write_all(&[self.block.len() as u8])?;
            out.write_all(&self.block)?;
            self.block.clear();
        }
        Ok(())
    }
}
