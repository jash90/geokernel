//! The files are read back with the decoder of the `image` crate.

use super::*;
use image::codecs::gif::GifDecoder;
use image::AnimationDecoder;

fn encode(frames: &[Frame], delay: u32, repeat: bool) -> Vec<u8> {
    let mut e = Encoder::new(Vec::new(), frames[0].width, frames[0].height, delay, repeat).unwrap();
    for frame in frames {
        e.add(frame).unwrap();
    }
    e.finish().unwrap();
    e.into_inner()
}

pub(crate) fn decode(bytes: &[u8]) -> Vec<(Frame, (u32, u32))> {
    let decoder = GifDecoder::new(std::io::Cursor::new(bytes)).expect("a GIF header");
    decoder
        .into_frames()
        .map(|frame| {
            let frame = frame.expect("a frame");
            let delay = frame.delay().numer_denom_ms();
            let image = frame.into_buffer();
            let (width, height) = image.dimensions();
            let pixels = image.pixels().map(|p| [p[0], p[1], p[2]]).collect();
            let frame = Frame {
                width: width as usize,
                height: height as usize,
                pixels,
            };
            (frame, delay)
        })
        .collect()
}

/// Numbers that look random and are the same on every run.
fn noise(seed: u64, len: usize) -> impl Iterator<Item = u64> {
    let mut x = seed;
    (0..len).map(move |_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x >> 8
    })
}

fn noisy(seed: u64, width: usize, height: usize, colors: u64) -> Frame {
    let pixels = noise(seed, width * height)
        .map(|v| {
            let v = v % colors;
            [v as u8, (v >> 8) as u8, (v * 7) as u8]
        })
        .collect();
    Frame {
        width,
        height,
        pixels,
    }
}

#[test]
fn the_reference_quantizes_every_frame_with_its_own_palette() {
    let source = [
        include_bytes!("../../tests/fixtures/gif/reference-0.png").as_slice(),
        include_bytes!("../../tests/fixtures/gif/reference-1.png").as_slice(),
        include_bytes!("../../tests/fixtures/gif/reference-2.png").as_slice(),
    ];
    let frames: Vec<_> = source
        .iter()
        .map(|bytes| {
            let image = image::load_from_memory(bytes).unwrap().to_rgb8();
            Frame {
                width: image.width() as usize,
                height: image.height() as usize,
                pixels: image.pixels().map(|pixel| pixel.0).collect(),
            }
        })
        .collect();
    let reference = include_bytes!("../../tests/fixtures/gif/reference.gif");
    let actual = encode(&frames, 50, true);
    assert_eq!(&actual[13..781], &reference[13..781]);
    let expected = decode(reference);
    let actual = decode(&actual);
    assert_eq!(actual.len(), 3);
    for (index, (got, want)) in actual.iter().zip(&expected).enumerate() {
        assert!(got == want, "frame {index}");
    }
}

/// Every length of the code stream around the places where the code size
/// grows and the dictionary is emptied.
#[test]
fn every_length_of_the_stream_is_read_back() {
    let long: Vec<_> = noise(9, 6000).map(|value| value as u8).collect();
    let mut lzw = lzw::Encoder::default();
    for len in (1u16..1200).chain(4000..4600) {
        let width = len.to_le_bytes();
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend([width[0], width[1], 1, 0, 0xf7, 0, 0]);
        for level in 0..=255 {
            bytes.extend([level; 3]);
        }
        bytes.extend([0x2c, 0, 0, 0, 0, width[0], width[1], 1, 0, 0]);
        let indices = &long[..usize::from(len)];
        lzw.write(indices, &mut bytes).unwrap();
        bytes.push(0x3b);
        let back = decode(&bytes);
        assert!(
            back[0]
                .0
                .pixels
                .iter()
                .copied()
                .eq(indices.iter().map(|i| [*i; 3])),
            "length {len}"
        );
    }
}

#[test]
fn a_run_of_one_colour_is_small() {
    let frame = Frame {
        width: 1000,
        height: 1000,
        pixels: vec![[255; 3]; 1_000_000],
    };
    let bytes = encode(std::slice::from_ref(&frame), 10, false);
    assert!(bytes.len() < 4000, "{}", bytes.len());
    assert!(decode(&bytes)[0].0 == frame);
}

#[test]
fn many_colours_are_quantized_to_near_ones() {
    let mut pixels = Vec::new();
    for y in 0..256usize {
        for x in 0..256usize {
            pixels.push([x as u8, y as u8, ((x + y) / 2) as u8]);
        }
    }
    let frame = Frame {
        width: 256,
        height: 256,
        pixels,
    };
    let back = decode(&encode(std::slice::from_ref(&frame), 10, false));
    let mut worst = 0;
    let mut total = 0u64;
    for (a, b) in frame.pixels.iter().zip(&back[0].0.pixels) {
        for (a, b) in a.iter().zip(b) {
            worst = worst.max(a.abs_diff(*b));
            total += u64::from(a.abs_diff(*b));
        }
    }
    assert!(worst <= 32, "{worst}");
    assert!(total / (3 * 65536) <= 6, "{total}");
}

#[test]
fn the_blocks_are_those_of_the_reference() {
    let frames = [noisy(1, 4, 4, 8), noisy(2, 4, 4, 8)];
    let plain = encode(&frames, 14, false);
    let looping = encode(&frames, 15, true);
    assert_eq!(&plain[..6], b"GIF89a");
    assert_eq!(&plain[6..13], &[4, 0, 4, 0, 0xf7, 0, 0]);
    // no loop block: the first frame follows the palette
    let after = 13 + 768;
    // 14 ms are one hundredth, 15 ms are two
    assert_eq!(&plain[after..after + 8], &[0x21, 0xf9, 4, 0, 1, 0, 0, 0]);
    assert_eq!(&looping[after..after + 14], b"\x21\xff\x0bNETSCAPE2.0");
    assert_eq!(&looping[after + 14..after + 19], &[3, 1, 0, 0, 0]);
    let frame = after + 19;
    assert_eq!(&looping[frame..frame + 8], &[0x21, 0xf9, 4, 0, 2, 0, 0, 0]);
    // the first image uses the global palette
    assert_eq!(plain[after + 8], 0x2c);
    assert_eq!(plain[after + 17], 0);
    assert_eq!(plain.last(), Some(&0x3b));
    let long_delay = encode(&frames, 655_370, false);
    assert_eq!(&long_delay[after + 4..after + 6], &[1, 0]);
}

#[test]
fn a_bad_frame_is_refused() {
    assert!(Encoder::new(Vec::new(), 0, 1, 10, false).is_err());
    assert!(Encoder::new(Vec::new(), 70_000, 1, 10, false).is_err());
    let mut e = Encoder::new(Vec::new(), 2, 2, u32::MAX, false).unwrap();
    assert!(e.finish().is_err());
    assert!(e.add(&noisy(1, 3, 2, 4)).is_err());
    let mut short = noisy(1, 2, 2, 4);
    short.pixels.pop();
    assert!(e.add(&short).is_err());
}
