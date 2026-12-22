// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/properties/FillType.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HatchingHandler.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The tile a fill pattern repeats (`HatchingHandler.getHatchingTexture`)
//! and the patterns there are (`FillType`): the size of the tile and what
//! it holds, in the coordinates of the 3 x 3 grid the reference draws in.
//! No drawing calls: the window rasterizes the tile and maps it onto the
//! region, as the texture paint of the reference does.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// The pattern of an interior fill (`FillType`), in the order of the
/// Filling combo, which is also the saved index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pattern {
    Standard,
    Hatch,
    Crosshatched,
    Chessboard,
    Dotted,
    Honeycomb,
    Brick,
    Weaving,
    Symbols,
    /// A picture (`FillType.IMAGE`) uses the selected asset as its tile.
    Image,
}

impl Pattern {
    /// The patterns the Filling combo offers.
    pub const ALL: [Self; 9] = [
        Self::Standard,
        Self::Hatch,
        Self::Crosshatched,
        Self::Chessboard,
        Self::Dotted,
        Self::Honeycomb,
        Self::Brick,
        Self::Weaving,
        Self::Symbols,
    ];

    /// The pattern of a saved `fillType`.
    pub fn from_code(code: u8) -> Option<Self> {
        if code == Self::Image.code() {
            return Some(Self::Image);
        }
        Self::ALL.get(usize::from(code)).copied()
    }

    /// The saved index of the pattern.
    pub fn code(self) -> u8 {
        self as u8
    }

    /// `FillType.isHatch`: every pattern but the plain fill and the image.
    pub fn is_hatch(self) -> bool {
        !matches!(self, Self::Standard | Self::Image)
    }

    /// Whether the tile follows the hatch angle (`FillingPanelD` shows the
    /// angle slider for these patterns only).
    pub fn has_angle(self) -> bool {
        !matches!(
            self,
            Self::Standard | Self::Dotted | Self::Honeycomb | Self::Symbols | Self::Image
        )
    }
}

/// What one tile of a pattern paints, in the coordinates of the 3 x 3 grid
/// `HatchingHandler` draws in. The tile that repeats is one cell of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// `drawLine`.
    Line([(f64, f64); 2]),
    /// `drawRect`: left, top, width, height.
    Frame([f64; 4]),
    /// `fillRect`: left, top, width, height.
    Block([f64; 4]),
    /// `draw(path)`: an open polyline.
    Path(Vec<(f64, f64)>),
    /// `fill(path)`: a polygon.
    Polygon(Vec<(f64, f64)>),
    /// `fill(ellipse)`: its top left and its diameter.
    Disc((f64, f64), f64),
    /// `drawString(symbol, 0, y)`: the baseline `y`.
    Symbol(f64),
}

/// The tile a pattern repeats: the cell `(left, top, width, height)` of the
/// 3 x 3 grid, in pixels, and what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub marks: Vec<Mark>,
}

/// `Math.round`: the nearest integer, half up, exactly.
fn round(a: f64) -> i64 {
    let r = (a + 0.5).floor();
    // `a + 0.5` may round up to the next integer when `a` is just below a
    // half; the sum then exceeds `a` by more than a half.
    if r - a > 0.5 {
        r as i64 - 1
    } else {
        r as i64
    }
}

/// A Java `int` from a `long`: the low 32 bits.
fn narrow(n: i64) -> i32 {
    (n as u32) as i32
}

/// `DoubleUtil.isEqual(x, y, eps)`.
fn equal(x: f64, y: f64) -> bool {
    x == y || (x - 1e-8) < y && y < (x + 1e-8)
}

/// The point size the symbol of a hatch is measured at:
/// `deriveFont(PLAIN, (int) (dist * 2.5))` for the clamped distance.
pub fn symbol_size(distance: i32) -> i32 {
    (f64::from(distance).clamp(5.0, 50.0) * 2.5) as i32
}

/// `drawHatching`: `slope` is `dist / cos(angle)`, positive below 90
/// degrees.
fn hatching(angle: f64, slope: f64, x_int: i32, y_int: i32) -> Vec<Mark> {
    let (x, h) = (f64::from(x_int), f64::from(y_int));
    let line = |a: (f64, f64), b: (f64, f64)| Mark::Line([a, b]);
    if angle == 0.0 {
        // horizontal
        vec![
            line((0.0, h), (3.0 * x, h)),
            line((0.0, 2.0 * h), (3.0 * x, 2.0 * h)),
        ]
    } else if equal(FRAC_PI_2, angle) {
        // vertical
        vec![
            line((x, 0.0), (x, 3.0 * h)),
            line((2.0 * x, 0.0), (2.0 * x, 3.0 * h)),
        ]
    } else if slope > 0.0 {
        vec![
            line((3.0 * x, 0.0), (0.0, 3.0 * h)),
            line((3.0 * x, h), (x, 3.0 * h)),
            line((2.0 * x, 0.0), (0.0, 2.0 * h)),
        ]
    } else {
        vec![
            line((0.0, 0.0), (3.0 * x, 3.0 * h)),
            line((0.0, h), (2.0 * x, 3.0 * h)),
            line((x, 0.0), (3.0 * x, 2.0 * h)),
        ]
    }
}

fn chessboard(distance: f64) -> Vec<Mark> {
    let d = narrow(distance as i64);
    let (d, half) = (f64::from(d), f64::from(d / 2));
    vec![
        Mark::Block([half, half, d, d]),
        Mark::Block([d + half, d + half, d, d]),
    ]
}

fn chessboard_diagonal(distance: f64) -> Vec<Mark> {
    let d = distance;
    vec![
        Mark::Polygon(vec![(d, d), (5.0 * d, d), (3.0 * d, 3.0 * d)]),
        Mark::Polygon(vec![(3.0 * d, 3.0 * d), (5.0 * d, 5.0 * d), (d, 5.0 * d)]),
    ]
}

fn honeycomb(distance: f64, center_x: f64) -> Vec<Mark> {
    let d = distance;
    let width = center_x + center_x;
    vec![
        Mark::Path(vec![
            (center_x, d),
            (center_x, 2.0 * d),
            (0.0, 2.0 * d + d / 2.0),
            (0.0, 3.0 * d),
        ]),
        Mark::Path(vec![
            (center_x, 2.0 * d),
            (width, 2.0 * d + d / 2.0),
            (width, 3.0 * d),
        ]),
        Mark::Path(vec![
            (0.0, 0.0),
            (0.0, d / 2.0),
            (center_x, d),
            (width, d / 2.0),
            (width, 0.0),
        ]),
    ]
}

fn weaving(angle: f64, distance: i32) -> Vec<Mark> {
    let d = f64::from(distance);
    let line = |a: (f64, f64), b: (f64, f64)| Mark::Line([a, b]);
    let frame = |x, y, w, h| Mark::Frame([x, y, w, h]);
    let block = |x, y, w, h| Mark::Block([x, y, w, h]);
    let m = |k: f64| k * d;
    if equal(FRAC_PI_4, angle) {
        // 45 degrees
        vec![
            line((m(2.0), d), (m(5.0), m(4.0))),
            line((m(3.0), 0.0), (m(6.0), m(3.0))),
            line((m(3.0), m(2.0)), (0.0, m(5.0))),
            line((m(4.0), m(3.0)), (d, m(6.0))),
            line((m(2.0), d), (d, m(2.0))),
            line((m(2.0), m(3.0)), (d, m(2.0))),
            line((m(4.0), m(5.0)), (m(6.0), m(3.0))),
            line((m(3.0), m(4.0)), (m(5.0), m(6.0))),
            Mark::Polygon(vec![
                (d, m(2.0)),
                (m(2.0), d),
                (m(3.0), m(2.0)),
                (m(2.0), m(3.0)),
            ]),
            Mark::Polygon(vec![
                (m(3.0), m(4.0)),
                (m(4.0), m(3.0)),
                (m(5.0), m(4.0)),
                (m(4.0), m(5.0)),
            ]),
        ]
    } else {
        // 0 degrees
        vec![
            frame(d, d, m(3.0), d),
            frame(m(2.0), m(2.0), d, m(3.0)),
            frame(m(3.0), m(3.0), m(3.0), d),
            frame(m(4.0), 0.0, d, m(3.0)),
            frame(-d, m(3.0), m(3.0), d),
            frame(m(4.0), m(4.0), d, m(3.0)),
            line((m(4.0), m(3.0)), (m(5.0), m(3.0))),
            line((m(4.0), m(4.0)), (m(5.0), m(4.0))),
            block(d, m(2.0), d, d),
            block(m(3.0), m(2.0), d, d),
            block(d, m(4.0), d, d),
            block(m(3.0), m(4.0), d, d),
        ]
    }
}

fn bricks(angle: f64, x_int: i32, y_int: i32) -> Vec<Mark> {
    let (x, y) = (f64::from(x_int), f64::from(y_int));
    let half = |v: i32| f64::from(v / 2);
    let line = |a: (f64, f64), b: (f64, f64)| Mark::Line([a, b]);
    if angle == 0.0 || equal(PI, angle) {
        vec![
            Mark::Frame([half(x_int), y, 2.0 * x, y]),
            line((x + half(x_int), half(y_int)), (x + half(x_int), y)),
            line(
                (x + half(x_int), 2.0 * y),
                (x + half(x_int), 2.0 * y + half(y_int)),
            ),
        ]
    } else if equal(FRAC_PI_2, angle) {
        vec![
            Mark::Frame([x, half(y_int), x, 2.0 * y]),
            line((half(x_int), y + half(y_int)), (x, y + half(y_int))),
            line(
                (2.0 * x, y + half(y_int)),
                (2.0 * x + half(x_int), y + half(y_int)),
            ),
        ]
    } else if equal(FRAC_PI_4, angle) {
        vec![
            line((3.0 * x, 0.0), (0.0, 3.0 * y)),
            line((3.0 * x, y), (x, 3.0 * y)),
            line((2.0 * x, 0.0), (0.0, 2.0 * y)),
            line((x + half(x_int), y + half(y_int)), (2.0 * x, 2.0 * y)),
        ]
    } else {
        vec![
            line((0.0, 0.0), (3.0 * x, 3.0 * y)),
            line((0.0, y), (2.0 * x, 3.0 * y)),
            line((x, 0.0), (3.0 * x, 2.0 * y)),
            line((x + half(x_int), y + half(y_int)), (x, 2.0 * y)),
        ]
    }
}

/// The angle, in steps of 5 degrees, and the distance in pixels that a tile
/// is drawn with for the saved ones: `getHatchingTexture` rounds the angle,
/// takes one outside 0 to 175 degrees for 0 and keeps the distance between 5
/// and 50.
pub fn drawn(angle: i32, distance: i32) -> (i32, i32) {
    let steps = round(f64::from(angle) / 5.0);
    let steps = if (0..36).contains(&steps) { steps } else { 0 };
    (steps as i32, distance.clamp(5, 50))
}

/// The tile of `pattern` for a saved angle and distance, as
/// `HatchingHandler.getHatchingTexture` makes it for the screen. `font` is
/// the ascent and the descent of the font at [`symbol_size`]; the symbols
/// of a hatch without a symbol make an empty tile.
pub fn tile(pattern: Pattern, angle: i32, distance: i32, font: Option<(f64, f64)>) -> Tile {
    let (steps, distance) = drawn(angle, distance);
    let a = f64::from(steps) * PI / 36.0;
    let mut dist = f64::from(distance);
    let x = dist / a.sin();
    let y = dist / a.cos();
    let mut x_int = narrow(round(x).abs());
    let mut y_int = narrow(round(y).abs());
    if a == 0.0 || equal(FRAC_PI_2, a) {
        // horizontal or vertical
        x_int = dist as i32;
        y_int = dist as i32;
    }
    let mut tile = Tile {
        left: x_int,
        top: y_int,
        width: x_int,
        height: y_int,
        marks: Vec::new(),
    };
    match pattern {
        Pattern::Standard | Pattern::Image => {}
        Pattern::Hatch => tile.marks = hatching(a, y, x_int, y_int),
        Pattern::Crosshatched => {
            tile.marks = hatching(a, y, x_int, y_int);
            // draw with complementary degrees
            tile.marks.extend(hatching(FRAC_PI_2 - a, -y, x_int, y_int));
        }
        Pattern::Chessboard => {
            // multiply for sin for to have the same size in 0 and 45
            if equal(FRAC_PI_4, a) {
                dist = round(dist * a.sin() / 2.0) as f64 * 2.0;
                tile.marks = chessboard_diagonal(dist / 2.0);
            } else {
                tile.marks = chessboard(dist);
            }
            // use a frame around middle square of our 3 x 3 grid
            tile.width = (dist * 2.0) as i32;
            tile.height = tile.width;
            tile.left = (dist / 2.0) as i32;
            tile.top = tile.left;
        }
        Pattern::Honeycomb => {
            let center_x = round(dist * 3.0_f64.sqrt() / 2.0) as f64;
            tile.marks = honeycomb(dist, center_x);
            tile.left = 0;
            tile.top = 0;
            tile.height = (dist * 3.0) as i32;
            tile.width = (2.0 * center_x) as i32;
        }
        Pattern::Weaving => {
            tile.top = x_int / 2;
            tile.left = tile.top;
            tile.height = x_int * 2;
            tile.width = tile.height;
            tile.marks = weaving(a, x_int / 2);
        }
        Pattern::Brick => {
            if a == 0.0 || equal(PI, a) || equal(FRAC_PI_2, a) {
                tile.top = x_int / 2;
                tile.left = tile.top;
                tile.width *= 2;
                tile.height *= 2;
            }
            tile.marks = bricks(a, x_int, y_int);
        }
        Pattern::Dotted => {
            let d = dist;
            tile.marks = [(d, d), (2.0 * d, d), (d, 2.0 * d), (2.0 * d, 2.0 * d)]
                .into_iter()
                .map(|at| Mark::Disc(at, 2.0))
                .collect();
        }
        Pattern::Symbols => {
            let Some((ascent, descent)) = font else {
                return tile;
            };
            let side = narrow(round(ascent + descent)) / 3;
            tile.marks.push(Mark::Symbol(round(ascent) as f64));
            tile.left = 0;
            tile.top = 0;
            tile.width = side * 3;
            tile.height = side * 3;
        }
    }
    tile
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(tile: &Tile) -> Vec<[(f64, f64); 2]> {
        tile.marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line([a, b]) => Some([*a, *b]),
                _ => None,
            })
            .collect()
    }

    /// The marks of `tile` with the tile's cell moved to the origin.
    fn local(tile: &Tile) -> Vec<Mark> {
        let (left, top) = (f64::from(tile.left), f64::from(tile.top));
        let point = |(x, y): (f64, f64)| (x - left, y - top);
        tile.marks
            .iter()
            .map(|mark| match mark {
                Mark::Line([a, b]) => Mark::Line([point(*a), point(*b)]),
                Mark::Frame([x, y, w, h]) => Mark::Frame([x - left, y - top, *w, *h]),
                Mark::Block([x, y, w, h]) => Mark::Block([x - left, y - top, *w, *h]),
                Mark::Path(points) => Mark::Path(points.iter().map(|&p| point(p)).collect()),
                Mark::Polygon(points) => Mark::Polygon(points.iter().map(|&p| point(p)).collect()),
                Mark::Disc(at, d) => Mark::Disc(point(*at), *d),
                Mark::Symbol(y) => Mark::Symbol(y - top),
            })
            .collect()
    }
    #[test]
    fn the_angle_snaps_to_five_degrees_and_stays_between_0_and_175() {
        for (saved, snapped) in [(47, 45), (43, 45), (42, 40), (12, 10), (177, 175), (183, 0)] {
            assert_eq!(
                tile(Pattern::Hatch, saved, 10, None),
                tile(Pattern::Hatch, snapped, 10, None),
                "{saved}"
            );
        }
        // Out of the range the angle is horizontal.
        for out in [-10, -5, 180, 200, 360] {
            assert_eq!(
                tile(Pattern::Hatch, out, 10, None),
                tile(Pattern::Hatch, 0, 10, None),
                "{out}"
            );
        }
    }

    #[test]
    fn the_distance_stays_between_5_and_50_pixels() {
        assert_eq!(
            tile(Pattern::Hatch, 45, 1, None),
            tile(Pattern::Hatch, 45, 5, None)
        );
        assert_eq!(
            tile(Pattern::Hatch, 45, 80, None),
            tile(Pattern::Hatch, 45, 50, None)
        );
        assert_eq!(symbol_size(1), 12);
        assert_eq!(symbol_size(10), 25);
        assert_eq!(symbol_size(99), 125);
    }

    #[test]
    fn the_tile_is_sized_from_the_distance_and_the_angle() {
        let at = |angle| tile(Pattern::Hatch, angle, 10, None);
        // x = dist / sin(a), y = dist / cos(a), each rounded: 14.14 -> 14.
        assert_eq!((at(45).width, at(45).height), (14, 14));
        assert_eq!((at(45).left, at(45).top), (14, 14));
        // 10 / sin(5°) = 114.7 and 10 / cos(5°) = 10.04.
        assert_eq!((at(5).width, at(5).height), (115, 10));
        // Horizontal and vertical: the distance on both axes.
        assert_eq!((at(0).width, at(0).height), (10, 10));
        assert_eq!((at(90).width, at(90).height), (10, 10));
        // Half-way rounding goes up: 10 / sin(15°) = 38.64, 10 / cos(15°) = 10.35.
        assert_eq!((at(15).width, at(15).height), (39, 10));
    }

    #[test]
    fn a_hatch_runs_through_the_middle_cell() {
        let horizontal = local(&tile(Pattern::Hatch, 0, 10, None));
        // The cell is the middle one of the grid: the lines run across it.
        assert_eq!(
            horizontal,
            vec![
                Mark::Line([(-10.0, 0.0), (20.0, 0.0)]),
                Mark::Line([(-10.0, 10.0), (20.0, 10.0)]),
            ]
        );
        let vertical = local(&tile(Pattern::Hatch, 90, 10, None));
        assert_eq!(
            vertical,
            vec![
                Mark::Line([(0.0, -10.0), (0.0, 20.0)]),
                Mark::Line([(10.0, -10.0), (10.0, 20.0)]),
            ]
        );
        // 45 degrees: from the top right to the bottom left of the cell,
        // and the neighbouring lines one tile apart.
        let diagonal = lines(&tile(Pattern::Hatch, 45, 10, None));
        assert_eq!(
            diagonal,
            vec![
                [(42.0, 0.0), (0.0, 42.0)],
                [(42.0, 14.0), (14.0, 42.0)],
                [(28.0, 0.0), (0.0, 28.0)],
            ]
        );
        // Past 90 degrees the lines run the other way.
        let reflex = lines(&tile(Pattern::Hatch, 135, 10, None));
        assert_eq!(
            reflex,
            vec![
                [(0.0, 0.0), (42.0, 42.0)],
                [(0.0, 14.0), (28.0, 42.0)],
                [(14.0, 0.0), (42.0, 28.0)],
            ]
        );
    }

    #[test]
    fn a_crosshatch_adds_the_complementary_direction() {
        let both = lines(&tile(Pattern::Crosshatched, 45, 10, None));
        assert_eq!(both.len(), 6);
        assert_eq!(both[..3], lines(&tile(Pattern::Hatch, 45, 10, None))[..]);
        assert_eq!(both[3..], lines(&tile(Pattern::Hatch, 135, 10, None))[..]);
        // Horizontal and vertical make a grid.
        let grid = lines(&tile(Pattern::Crosshatched, 0, 10, None));
        assert_eq!(grid.len(), 4);
        assert_eq!(grid[2..], lines(&tile(Pattern::Hatch, 90, 10, None))[..]);
    }

    #[test]
    fn a_chessboard_is_upright_or_diagonal() {
        let upright = tile(Pattern::Chessboard, 0, 10, None);
        assert_eq!(
            (upright.left, upright.top, upright.width, upright.height),
            (5, 5, 20, 20)
        );
        assert_eq!(
            upright.marks,
            vec![
                Mark::Block([5.0, 5.0, 10.0, 10.0]),
                Mark::Block([15.0, 15.0, 10.0, 10.0])
            ]
        );
        // At 45 degrees the cells shrink by the sine, to an even number.
        let diagonal = tile(Pattern::Chessboard, 45, 10, None);
        // The distance shrinks by the sine, to an even number, and sizes
        // the cell with it.
        assert_eq!(
            (diagonal.left, diagonal.top, diagonal.width, diagonal.height),
            (4, 4, 16, 16)
        );
        let d = 4.0;
        assert_eq!(
            diagonal.marks,
            vec![
                Mark::Polygon(vec![(d, d), (5.0 * d, d), (3.0 * d, 3.0 * d)]),
                Mark::Polygon(vec![(3.0 * d, 3.0 * d), (5.0 * d, 5.0 * d), (d, 5.0 * d)]),
            ]
        );
        // Any other angle is upright.
        assert_eq!(tile(Pattern::Chessboard, 30, 10, None).marks, upright.marks);
    }

    #[test]
    fn honeycomb_weaving_and_brick_take_their_own_cells() {
        let comb = tile(Pattern::Honeycomb, 45, 10, None);
        // round(10 * sqrt(3) / 2) = 9.
        assert_eq!(
            (comb.left, comb.top, comb.width, comb.height),
            (0, 0, 18, 30)
        );
        assert_eq!(comb.marks.len(), 3);
        assert!(matches!(comb.marks[2], Mark::Path(ref points) if points.len() == 5));

        let woven = tile(Pattern::Weaving, 45, 10, None);
        assert_eq!(
            (woven.left, woven.top, woven.width, woven.height),
            (7, 7, 28, 28)
        );
        assert_eq!(woven.marks.len(), 10);
        let plain = tile(Pattern::Weaving, 0, 10, None);
        assert_eq!((plain.left, plain.width), (5, 20));
        assert_eq!(plain.marks.len(), 12);

        // The bricks stand straight at 0, 90 and 180 degrees only: there
        // the cell is doubled and starts at half the tile.
        let flat = tile(Pattern::Brick, 0, 10, None);
        assert_eq!(
            (flat.left, flat.top, flat.width, flat.height),
            (5, 5, 20, 20)
        );
        assert_eq!(flat.marks.len(), 3);
        let upright = tile(Pattern::Brick, 90, 10, None);
        assert_eq!((upright.left, upright.width), (5, 20));
        assert!(matches!(
            upright.marks[0],
            Mark::Frame([10.0, 5.0, 10.0, 20.0])
        ));
        let diagonal = tile(Pattern::Brick, 45, 10, None);
        assert_eq!(
            (diagonal.left, diagonal.top, diagonal.width, diagonal.height),
            (14, 14, 14, 14)
        );
        assert_eq!(diagonal.marks.len(), 4);
        // The only angles the brick slider offers.
        assert_eq!(tile(Pattern::Brick, 180, 10, None).marks, flat.marks);
    }

    #[test]
    fn dots_and_symbols() {
        let dots = tile(Pattern::Dotted, 0, 10, None);
        assert_eq!((dots.width, dots.height), (10, 10));
        assert_eq!(
            dots.marks,
            vec![
                Mark::Disc((10.0, 10.0), 2.0),
                Mark::Disc((20.0, 10.0), 2.0),
                Mark::Disc((10.0, 20.0), 2.0),
                Mark::Disc((20.0, 20.0), 2.0),
            ]
        );
        // The angle still sizes the cell of the dots.
        let tilted = tile(Pattern::Dotted, 45, 10, None);
        assert_eq!((tilted.width, tilted.height), (14, 14));

        // Without a symbol the tile is empty.
        let none = tile(Pattern::Symbols, 45, 10, None);
        assert!(none.marks.is_empty());
        assert_eq!((none.width, none.height), (14, 14));
        // With one, the cell is three times the rounded line height over
        // three, and the symbol sits on the ascent of the larger font.
        let dollar = tile(Pattern::Symbols, 45, 10, Some((22.6, 5.4)));
        assert_eq!(
            (dollar.left, dollar.top, dollar.width, dollar.height),
            (0, 0, 27, 27)
        );
        assert_eq!(dollar.marks, vec![Mark::Symbol(23.0)]);
        assert_eq!(
            tile(Pattern::Symbols, 45, 50, Some((112.0, 27.0))).width,
            138
        );
    }

    #[test]
    fn patterns_round_trip_their_saved_code() {
        for (code, pattern) in Pattern::ALL.iter().enumerate() {
            assert_eq!(Pattern::from_code(code as u8), Some(*pattern));
        }
        assert_eq!(Pattern::from_code(9), Some(Pattern::Image));
        assert_eq!(Pattern::from_code(10), None);
        assert_eq!(Pattern::from_code(255), None);
        assert_eq!(
            Pattern::ALL
                .iter()
                .filter(|p| p.has_angle())
                .collect::<Vec<_>>(),
            [
                &Pattern::Hatch,
                &Pattern::Crosshatched,
                &Pattern::Chessboard,
                &Pattern::Brick,
                &Pattern::Weaving
            ]
        );
        assert!(Pattern::Symbols.is_hatch() && !Pattern::Standard.is_hatch());
    }
}
