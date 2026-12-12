/*
 * NeuQuant Neural-Net Quantization Algorithm
 * ------------------------------------------
 *
 * Copyright (c) 1994 Anthony Dekker
 *
 * NEUQUANT Neural-Net quantization algorithm by Anthony Dekker, 1994. See
 * "Kohonen neural networks for optimal colour quantization" in "Network:
 * Computation in Neural Systems" Vol. 5 (1994) pp 351-367. for a discussion of
 * the algorithm.
 *
 * Any party obtaining a copy of these files from the author, directly or
 * indirectly, is granted, free of charge, a full and unrestricted irrevocable,
 * world-wide, paid up, royalty-free, nonexclusive right and license to deal in
 * this software and documentation files (the "Software"), including without
 * limitation the rights to use, copy, modify, merge, publish, distribute,
 * sublicense, and/or sell copies of the Software, and to permit persons who
 * receive copies from any such party to do so, with the only requirement being
 * that this copyright notice remain intact.
 */

//! NeuQuant as used by the desktop GIF encoder at quality 1.
//!
//! Port of `desktop/gui/util/NeuQuant.java` at 112919f2d450ec7430a5cd3b65dba226fdc43b74.
//! Swapping the outer channels leaves Manhattan distance and the green index unchanged.

const COLORS: usize = 256;
const BIAS: i32 = 1 << 16;
const COLOR_SHIFT: u32 = 4;
const ALPHA: i32 = 1 << 10;
const RADIUS: usize = 32;

struct Network {
    colors: [[i32; 3]; COLORS],
    frequency: [i32; COLORS],
    bias: [i32; COLORS],
}

fn distance(a: [i32; 3], b: [i32; 3]) -> i32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}

fn move_towards(color: &mut [i32; 3], sample: [i32; 3], weight: i32, divisor: i32) {
    for (channel, sample) in color.iter_mut().zip(sample) {
        *channel -= weight * (*channel - sample) / divisor;
    }
}

impl Network {
    fn new() -> Self {
        Self {
            colors: std::array::from_fn(|i| [(i as i32) << COLOR_SHIFT; 3]),
            frequency: [BIAS / COLORS as i32; COLORS],
            bias: [0; COLORS],
        }
    }

    fn winner(&mut self, sample: [i32; 3]) -> usize {
        let (mut closest, mut best_distance) = (0, i32::MAX);
        let (mut winner, mut best_biased) = (0, i32::MAX);
        for (i, &color) in self.colors.iter().enumerate() {
            let distance = distance(color, sample);
            if distance < best_distance {
                (closest, best_distance) = (i, distance);
            }
            let biased = distance - (self.bias[i] >> (16 - COLOR_SHIFT));
            if biased < best_biased {
                (winner, best_biased) = (i, biased);
            }
            let decay = self.frequency[i] >> 10;
            self.frequency[i] -= decay;
            self.bias[i] += decay << 10;
        }
        self.frequency[closest] += BIAS >> 10;
        self.bias[closest] -= BIAS;
        winner
    }

    fn learn(&mut self, pixels: &[[u8; 3]]) {
        let step = if pixels.len() < 503 {
            1
        } else {
            [499, 491, 487]
                .into_iter()
                .find(|&prime| !pixels.len().is_multiple_of(prime))
                .unwrap_or(503)
        };

        let mut position = 0;
        let delta = (pixels.len() / 100).max(1);
        let mut alpha = ALPHA;
        let mut radius = RADIUS * 64;
        let mut powers = [0; RADIUS];
        let mut neighbours = RADIUS;
        let update = |powers: &mut [i32; RADIUS], radius: usize, alpha| {
            let square = (radius * radius) as i32;
            for (offset, weight) in powers.iter_mut().take(radius).enumerate() {
                *weight = alpha * ((square - (offset * offset) as i32) * 256 / square);
            }
        };
        update(&mut powers, neighbours, alpha);

        for i in 1..=pixels.len() {
            let sample = pixels[position].map(|channel| i32::from(channel) << COLOR_SHIFT);
            let winner = self.winner(sample);
            move_towards(&mut self.colors[winner], sample, alpha, ALPHA);
            let start = winner.saturating_sub(neighbours.saturating_sub(1));
            let end = (winner + neighbours.max(1)).min(COLORS);
            for (index, color) in self.colors.iter_mut().enumerate().take(end).skip(start) {
                if index != winner {
                    move_towards(color, sample, powers[index.abs_diff(winner)], ALPHA * 256);
                }
            }

            position = (position + step) % pixels.len();
            if i.is_multiple_of(delta) {
                alpha -= alpha / 30;
                radius -= radius / 30;
                neighbours = radius / 64;
                update(&mut powers, neighbours, alpha);
            }
        }
    }
}

pub(super) struct Palette {
    table: [u8; 3 * COLORS],
    sorted: [[i32; 3]; COLORS],
    original: [u8; COLORS],
    green: [usize; COLORS],
}

impl Palette {
    pub(super) fn train(pixels: &[[u8; 3]]) -> Self {
        let mut network = Network::new();
        network.learn(pixels);
        let mut sorted = network
            .colors
            .map(|color| color.map(|channel| channel >> COLOR_SHIFT));
        let mut table = [0; 3 * COLORS];
        for (bytes, color) in table.as_chunks_mut::<3>().0.iter_mut().zip(sorted) {
            *bytes = color.map(|channel| channel as u8);
        }

        // Match NeuQuant's selection sort so ties resolve in the same order.
        let mut original = std::array::from_fn(|i| i as u8);
        let mut green = [0; COLORS];
        let (mut previous, mut start) = (0, 0);
        for i in 0..COLORS {
            let min = (i..COLORS).min_by_key(|&j| sorted[j][1]).unwrap();
            sorted.swap(i, min);
            original.swap(i, min);
            let channel = sorted[i][1] as usize;
            if channel != previous {
                green[previous] = (start + i) / 2;
                green[previous + 1..channel].fill(i);
                previous = channel;
                start = i;
            }
        }
        green[previous] = (start + COLORS - 1) / 2;
        green[previous + 1..].fill(COLORS - 1);
        Self {
            table,
            sorted,
            original,
            green,
        }
    }

    pub(super) fn table(&self) -> &[u8; 3 * COLORS] {
        &self.table
    }

    pub(super) fn index(&self, pixels: &[[u8; 3]], indices: &mut Vec<u8>) {
        indices.clear();
        indices.reserve(pixels.len());
        let mut last_pixel = None;
        let mut index = 0;
        for &pixel in pixels {
            if Some(pixel) != last_pixel {
                index = self.closest(pixel);
                last_pixel = Some(pixel);
            }
            indices.push(index);
        }
    }

    fn closest(&self, pixel: [u8; 3]) -> u8 {
        let target = pixel.map(i32::from);
        let start = self.green[usize::from(pixel[1])];
        let mut up = start;
        let mut down = start;
        let mut best = 0;
        let mut best_distance = 1000;
        while up < COLORS || down > 0 {
            if up < COLORS {
                let i = up;
                up += 1;
                if self.sorted[i][1] - target[1] >= best_distance {
                    up = COLORS;
                } else {
                    let distance = distance(self.sorted[i], target);
                    if distance < best_distance {
                        (best, best_distance) = (i, distance);
                    }
                }
            }
            if down > 0 {
                down -= 1;
                let i = down;
                if target[1] - self.sorted[i][1] >= best_distance {
                    down = 0;
                } else {
                    let distance = distance(self.sorted[i], target);
                    if distance < best_distance {
                        (best, best_distance) = (i, distance);
                    }
                }
            }
        }
        self.original[best]
    }
}
