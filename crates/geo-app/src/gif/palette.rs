//! The 256 colours of a frame: its own colours when there are no more, else
//! a median cut over its colours at five bits a channel.

const COLORS: usize = 256;
const BITS: u32 = 5;
const CELLS: usize = 1 << (3 * BITS);
const SLOTS: usize = 1 << 10;

#[derive(Clone, Copy, Default)]
struct Cell {
    count: u64,
    sum: [u64; 3],
}

#[derive(Default)]
pub(super) struct Palette {
    colors: Vec<[u8; 3]>,
    /// A hash table of the exact colours, with the index of each.
    slots: Vec<Option<([u8; 3], u8)>>,
    cells: Vec<Cell>,
    cell_index: Vec<u8>,
}

fn cell_of([r, g, b]: [u8; 3]) -> usize {
    let part = |v: u8| usize::from(v >> (8 - BITS));
    part(r) << (2 * BITS) | part(g) << BITS | part(b)
}

/// The channels of a cell.
fn channels(cell: usize) -> [usize; 3] {
    let mask = (1 << BITS) - 1;
    [cell >> (2 * BITS), cell >> BITS & mask, cell & mask]
}

impl Palette {
    /// The colours padded to 256.
    pub(super) fn table(&self) -> [u8; 3 * COLORS] {
        let mut table = [0; 3 * COLORS];
        for (to, from) in table.as_chunks_mut::<3>().0.iter_mut().zip(&self.colors) {
            to.copy_from_slice(from);
        }
        table
    }

    /// Chooses the colours of `pixels` and gives each pixel its index.
    pub(super) fn index(&mut self, pixels: &[[u8; 3]], indices: &mut Vec<u8>) {
        indices.clear();
        indices.reserve(pixels.len());
        if self.exact(pixels, indices) {
            return;
        }
        indices.clear();
        self.cut(pixels);
        indices.extend(pixels.iter().map(|&p| self.cell_index[cell_of(p)]));
    }

    /// Whether at most 256 colours were enough.
    fn exact(&mut self, pixels: &[[u8; 3]], indices: &mut Vec<u8>) -> bool {
        self.colors.clear();
        self.slots.clear();
        self.slots.resize(SLOTS, None);
        let mut last = None;
        for &pixel in pixels {
            if let Some((color, index)) = last {
                if color == pixel {
                    indices.push(index);
                    continue;
                }
            }
            let [r, g, b] = pixel.map(u32::from);
            let hash = (r << 16 | g << 8 | b).wrapping_mul(0x9E37_79B1) >> 22;
            let mut slot = hash as usize & (SLOTS - 1);
            let index = loop {
                match self.slots[slot] {
                    Some((color, index)) if color == pixel => break index,
                    Some(_) => slot = (slot + 1) & (SLOTS - 1),
                    None => {
                        if self.colors.len() == COLORS {
                            return false;
                        }
                        let index = self.colors.len() as u8;
                        self.colors.push(pixel);
                        self.slots[slot] = Some((pixel, index));
                        break index;
                    }
                }
            };
            last = Some((pixel, index));
            indices.push(index);
        }
        true
    }

    fn cut(&mut self, pixels: &[[u8; 3]]) {
        self.cells.clear();
        self.cells.resize(CELLS, Cell::default());
        for &pixel in pixels {
            let cell = &mut self.cells[cell_of(pixel)];
            cell.count += 1;
            for (sum, v) in cell.sum.iter_mut().zip(pixel) {
                *sum += u64::from(v);
            }
        }
        let used: Vec<usize> = (0..CELLS).filter(|&c| self.cells[c].count > 0).collect();
        let mut boxes = vec![used];
        while boxes.len() < COLORS {
            // the box with the most pixels times its longest side
            let mut best: Option<(u64, usize, usize)> = None;
            for (i, cells) in boxes.iter().enumerate() {
                if cells.len() < 2 {
                    continue;
                }
                let (channel, side) = longest(cells);
                let count: u64 = cells.iter().map(|&c| self.cells[c].count).sum();
                let weight = count * side as u64;
                if best.is_none_or(|(most, _, _)| weight > most) {
                    best = Some((weight, i, channel));
                }
            }
            let Some((_, i, channel)) = best else {
                break;
            };
            let mut cells = std::mem::take(&mut boxes[i]);
            cells.sort_by_key(|&c| (channels(c)[channel], c));
            let half = cells.iter().map(|&c| self.cells[c].count).sum::<u64>() / 2;
            let mut seen = 0;
            let mut at = 0;
            while at + 1 < cells.len() && (at == 0 || seen < half) {
                seen += self.cells[cells[at]].count;
                at += 1;
            }
            let upper = cells.split_off(at);
            boxes[i] = cells;
            boxes.push(upper);
        }
        self.colors.clear();
        self.cell_index.clear();
        self.cell_index.resize(CELLS, 0);
        for (i, cells) in boxes.iter().enumerate() {
            let mut total = Cell::default();
            for &c in cells {
                total.count += self.cells[c].count;
                for (sum, v) in total.sum.iter_mut().zip(self.cells[c].sum) {
                    *sum += v;
                }
                self.cell_index[c] = i as u8;
            }
            let half = total.count / 2;
            self.colors.push(
                total
                    .sum
                    .map(|sum| ((sum + half) / total.count.max(1)) as u8),
            );
        }
    }
}

/// The channel the cells spread most in, and how far.
fn longest(cells: &[usize]) -> (usize, usize) {
    let mut low = [usize::MAX; 3];
    let mut high = [0; 3];
    for &cell in cells {
        for (i, v) in channels(cell).into_iter().enumerate() {
            low[i] = low[i].min(v);
            high[i] = high[i].max(v);
        }
    }
    (0..3)
        .map(|i| (i, high[i] - low[i]))
        .max_by_key(|&(i, side)| (side, 3 - i))
        .unwrap_or((0, 0))
}
