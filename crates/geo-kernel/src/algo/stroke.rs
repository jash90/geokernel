// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdPenStroke.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLocusStroke.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! Pen strokes (`PenStroke`): the points of a freehand stroke, smoothed
//! once into lines and cubic Bezier pieces and then frozen. A stroke reads
//! no objects; it only remembers the coordinates of its creation.

use std::fmt::Write as _;
use std::sync::Arc;

use super::intersect::conics::cubic as solve_cubic;
use super::vector::VectorDef;
use crate::kernel::{Construction, Def, Id, Kind, Value};
use crate::tol::{MAX_PRECISION, STANDARD_PRECISION};

/// How a stroke point continues the path (the codes of saved files).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segment {
    /// A straight line from the point before.
    Line,
    /// The start of a subpath.
    Move,
    /// The end point of a cubic piece whose two control points come before.
    Curve,
    /// A control point of a cubic piece.
    Control,
}

impl Segment {
    /// The code of the segment type in saved files.
    pub fn code(self) -> u8 {
        match self {
            Self::Line => 0,
            Self::Move => 1,
            Self::Curve => 3,
            Self::Control => 4,
        }
    }

    /// The segment type of a saved code; unknown codes draw lines, as the
    /// reference reader does.
    pub fn from_code(code: f64) -> Self {
        // the reader truncates the code to an integer
        match code as i32 {
            1 => Self::Move,
            3 => Self::Curve,
            4 => Self::Control,
            _ => Self::Line,
        }
    }
}

/// One operation of the drawing of a stroke (see [`StrokeData::path`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathOp {
    Move([f64; 2]),
    Line([f64; 2]),
    /// A quadratic piece: its control point and its end.
    Quad([f64; 2], [f64; 2]),
    /// A cubic piece: its two control points and its end.
    Cubic([f64; 2], [f64; 2], [f64; 2]),
}

/// One point of a stroke. A subpath break has a non-finite `x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokePoint {
    pub x: f64,
    pub y: f64,
    pub segment: Segment,
}

impl StrokePoint {
    const BREAK: Self = Self {
        x: f64::NAN,
        y: f64::NAN,
        segment: Segment::Line,
    };

    fn new(x: f64, y: f64, segment: Segment) -> Self {
        Self { x, y, segment }
    }

    /// Whether the point is no subpath break.
    pub fn is_defined(&self) -> bool {
        self.x.is_finite()
    }

    fn with(self, segment: Segment) -> Self {
        Self { segment, ..self }
    }
}

/// The frozen points of a stroke; undefined for `PenStroke()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StrokeData {
    pub points: Arc<Vec<StrokePoint>>,
    pub defined: bool,
}

impl StrokeData {
    pub(crate) fn value(&self) -> Value {
        if self.defined {
            Value::PenStroke {
                len: u32::try_from(self.points.len()).unwrap_or(u32::MAX),
            }
        } else {
            Value::Undefined
        }
    }

    /// The finite points without subpath breaks.
    pub fn defined_points(&self) -> impl Iterator<Item = &StrokePoint> {
        self.points.iter().filter(|p| p.is_defined())
    }

    /// Bounds of the defined points: xmin, xmax, ymin, ymax.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        self.defined_points()
            .filter(|p| p.y.is_finite())
            .fold(None, |bounds, p| {
                let [x0, x1, y0, y1] = bounds.unwrap_or([p.x, p.x, p.y, p.y]);
                Some([x0.min(p.x), x1.max(p.x), y0.min(p.y), y1.max(p.y)])
            })
    }

    /// The drawing of the stroke as path operations, as the reference
    /// plots a locus (`CurvePlotterUtils.draw` into `GeneralPathClipped`):
    /// a point with a non-finite coordinate ends the subpath and the next
    /// finite point starts one, whatever its code; a curve end draws a cubic
    /// piece after two control points, a quadratic one after one, and
    /// nothing without; a move that nothing follows is closed with a line to
    /// itself, which the round cap of the pen shows as a dot.
    pub fn path(&self) -> Vec<PathOp> {
        let mut ops = Vec::new();
        let mut gap = true;
        let mut last_move: Option<[f64; 2]> = None;
        let mut current: Option<[f64; 2]> = None;
        // the control points stay with the path across moves and gaps
        let (mut c1, mut c2): (Option<[f64; 2]>, Option<[f64; 2]>) = (None, None);
        for p in self.points.iter() {
            if !(p.x.is_finite() && p.y.is_finite()) {
                gap = true;
                continue;
            }
            let at = [p.x, p.y];
            match p.segment {
                Segment::Control | Segment::Curve if !gap => {
                    if p.segment == Segment::Control {
                        if c1.is_none() {
                            c1 = Some(at);
                        } else {
                            c2 = Some(at);
                        }
                    } else if let (Some(a), Some(b)) = (c1, c2) {
                        ops.push(PathOp::Cubic(a, b, at));
                        current = Some(at);
                        (c1, c2) = (None, None);
                    } else if let Some(a) = c1 {
                        ops.push(PathOp::Quad(a, at));
                        current = Some(at);
                        (c1, c2) = (None, None);
                    }
                    last_move = None;
                }
                Segment::Line if !gap => {
                    ops.push(if current.is_some() {
                        PathOp::Line(at)
                    } else {
                        PathOp::Move(at)
                    });
                    current = Some(at);
                    last_move = None;
                }
                _ => {
                    if let Some(m) = last_move {
                        ops.push(PathOp::Line(m));
                    }
                    ops.push(PathOp::Move(at));
                    current = Some(at);
                    last_move = Some(at);
                }
            }
            gap = false;
        }
        if let Some(m) = last_move {
            ops.push(PathOp::Line(m));
        }
        ops
    }

    /// The subpaths of [`StrokeData::path`] as polylines, each curved piece
    /// flattened into `steps` chords. A subpath whose points all coincide
    /// is a run of one point, a dot.
    pub fn runs(&self, steps: usize) -> Vec<Vec<(f64, f64)>> {
        let steps = steps.max(1);
        let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut run: Vec<(f64, f64)> = Vec::new();
        let mut flush = |run: &mut Vec<(f64, f64)>| {
            if run.windows(2).all(|w| w[0] == w[1]) {
                run.truncate(1);
            }
            if !run.is_empty() {
                runs.push(std::mem::take(run));
            }
        };
        for op in self.path() {
            let start = run.last().copied();
            match op {
                PathOp::Move([x, y]) => {
                    flush(&mut run);
                    run.push((x, y));
                }
                PathOp::Line([x, y]) => run.push((x, y)),
                PathOp::Quad([cx, cy], [x, y]) => {
                    let (sx, sy) = start.unwrap_or((x, y));
                    for k in 1..steps {
                        let t = k as f64 / steps as f64;
                        let u = 1.0 - t;
                        run.push((
                            u * u * sx + 2.0 * u * t * cx + t * t * x,
                            u * u * sy + 2.0 * u * t * cy + t * t * y,
                        ));
                    }
                    run.push((x, y));
                }
                PathOp::Cubic([ax, ay], [bx, by], [x, y]) => {
                    let (sx, sy) = start.unwrap_or((x, y));
                    let xs = cubic(sx, ax, bx, x);
                    let ys = cubic(sy, ay, by, y);
                    for k in 1..steps {
                        let t = k as f64 / steps as f64;
                        run.push((evaluate(&xs, t), evaluate(&ys, t)));
                    }
                    run.push((x, y));
                }
            }
        }
        flush(&mut run);
        runs
    }

    /// The stroke of saved points (`x, y, code` triplets), as the reference
    /// reader restores them: a move after other points starts a new
    /// subpath, and the stroke ends with a break.
    pub fn from_triplets(triplets: &[f64]) -> Self {
        let mut points = Vec::with_capacity(triplets.len() / 3 + 1);
        for &[x, y, code] in triplets.as_chunks::<3>().0 {
            if x.is_finite() {
                let segment = Segment::from_code(code);
                if segment == Segment::Move && !points.is_empty() {
                    trailing_break(&mut points);
                }
                points.push(StrokePoint::new(x, y, segment));
            } else {
                points.push(StrokePoint::BREAK);
            }
        }
        trailing_break(&mut points);
        Self {
            points: Arc::new(points),
            defined: true,
        }
    }

    /// The stroke of exactly the given points (`x, y, code` triplets, a
    /// non-finite `x` for a break): nothing is added. This is the live shape
    /// of a stroke of the pen before any reload: `GeoLocusStroke.addSegment`
    /// appends a move and a line for a short gesture and no break after
    /// them, and `appendPointArray` puts none before the next gesture
    /// either. Only the reader of a file (`setBezierCoords`, see
    /// [`StrokeData::from_triplets`]) adds those breaks.
    pub fn from_raw_triplets(triplets: &[f64]) -> Self {
        let points = triplets
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[x, y, code]| {
                if x.is_finite() {
                    StrokePoint::new(x, y, Segment::from_code(code))
                } else {
                    StrokePoint::BREAK
                }
            })
            .collect();
        Self {
            points: Arc::new(points),
            defined: true,
        }
    }

    /// Whether [`StrokeData::from_triplets`] of the saved triplets gives
    /// these points again: the reader would add no break, because the stroke
    /// ends with one and every move after the first point follows one.
    pub fn reloads_unchanged(&self) -> bool {
        let points = self.points.as_slice();
        points.last().is_none_or(|last| !last.is_defined())
            && points.windows(2).all(|pair| {
                !(pair[0].is_defined() && pair[1].is_defined() && pair[1].segment == Segment::Move)
            })
    }

    /// The stroke as the reference has it once it read its own XML again:
    /// every number with the five significant digits of the file
    /// (`appendBezierCoords`) and the breaks of the reader
    /// (`setBezierCoords`). An undo and a redo do that to every stroke of the
    /// document. `None` when the stroke stays as it is.
    pub fn read_again(&self) -> Option<Self> {
        if !self.defined {
            return None;
        }
        crate::expr::charge(self.points.len() as u64);
        let unread = |v: f64| {
            let read = file_number(v);
            read != v && !(read.is_nan() && v.is_nan())
        };
        let exact = |p: &StrokePoint| p.is_defined() && (unread(p.x) || unread(p.y));
        if self.reloads_unchanged() && !self.points.iter().any(exact) {
            return None;
        }
        let mut triplets = self.triplets();
        for point in triplets.as_chunks_mut::<3>().0 {
            point[0] = file_number(point[0]);
            point[1] = file_number(point[1]);
        }
        let read = Self::from_triplets(&triplets);
        // the breaks of the reader can make it too long to be saved again
        fits_saved_limit(&read).then_some(read)
    }

    /// Whether the strokes have the same lines: breaks at the same places,
    /// points of the same kind between them and coordinates that are `close`.
    pub fn has_lines_of(&self, other: &Self, close: impl Fn(f64, f64) -> bool) -> bool {
        self.defined == other.defined
            && self.points.len() == other.points.len()
            && self.points.iter().zip(other.points.iter()).all(|(p, q)| {
                match (p.is_defined(), q.is_defined()) {
                    (true, true) => p.segment == q.segment && close(p.x, q.x) && close(p.y, q.y),
                    (p, q) => p == q,
                }
            })
    }

    /// The saved triplets of the points, `NaN,NaN,0` for a break.
    pub fn triplets(&self) -> Vec<f64> {
        self.points
            .iter()
            .flat_map(|p| {
                if p.is_defined() {
                    [p.x, p.y, f64::from(p.segment.code())]
                } else {
                    [f64::NAN, f64::NAN, 0.0]
                }
            })
            .collect()
    }

    /// The stroke without its parts inside `rect`, the world rectangle
    /// `[x_min, y_min, width, height]` of the eraser
    /// (`GeoLocusStroke.deletePart`): `Ok(None)` when nothing is left,
    /// otherwise the remaining points. A stroke the eraser does not change
    /// is returned as a clone that shares its points (`Arc::ptr_eq`), so a
    /// caller can tell "no progress" without comparing breaks, which are
    /// `NaN` and never equal.
    ///
    /// As in the reference, a point is inside when it is on the lower edges
    /// but not on the upper ones (`Rectangle2D.contains`), the crossings of
    /// a piece are found on the real line or cubic (never on chords of a
    /// flattened curve), ordered by their distance from the start of the
    /// piece, and a cut cubic piece continues as a line to its crossing.
    ///
    /// Errors: a rectangle that is not finite or has no positive size; a
    /// stroke or a result beyond the saved limit; and a stroke that ends
    /// inside a cubic piece, where the reference fails and leaves the
    /// stroke as it is.
    pub fn erase_rect(&self, rect: [f64; 4]) -> Result<Option<Self>, String> {
        let [x, y, width, height] = rect;
        let valid = rect.iter().all(|v| v.is_finite())
            && width > 0.0
            && height > 0.0
            && (x + width).is_finite()
            && (y + height).is_finite();
        if !valid {
            return Err(format!("`{rect:?}` is no rectangle to erase"));
        }
        let points = self.points.as_slice();
        if points.len() > MAX_ERASE_POINTS {
            return Err(erase_limit());
        }
        // one pass with a bounded number of operations for each point
        crate::expr::charge(points.len() as u64);
        let kept = erase(
            points,
            EraseRect {
                x,
                y,
                width,
                height,
            },
        )?;
        if kept.is_empty() {
            return Ok(None);
        }
        if same_points(&kept, points) {
            return Ok(Some(self.clone()));
        }
        let erased = Self {
            points: Arc::new(kept),
            defined: self.defined,
        };
        if !fits_saved_limit(&erased) {
            return Err(erase_limit());
        }
        Ok(Some(erased))
    }
}

/// The longest saved coordinate text of a stroke, in bytes: the import
/// limit of an XML attribute, which the `strokeBezierCoords` value is. A
/// stroke whose points would not fit is made undefined when it is created
/// or restored, so that a stroke never fails to be saved, journaled or
/// read back later.
pub const MAX_SAVED_COORDS_BYTES: usize = 1 << 20;

// Exact journal coordinates can use more digits than the XML representation.
const MAX_JOURNAL_COORDS_BYTES: usize = 3 * MAX_SAVED_COORDS_BYTES;

/// Whether the saved coordinates of `data` fit [`MAX_SAVED_COORDS_BYTES`].
pub fn fits_saved_limit(data: &StrokeData) -> bool {
    // Two signed scientific values of at most 12 bytes, a code and three commas.
    let points = data.points.len();
    points <= MAX_SAVED_COORDS_BYTES / 28
        || (points <= MAX_SAVED_COORDS_BYTES / 10 + 1
            && saved_coords(data).len() <= MAX_SAVED_COORDS_BYTES)
}

/// `data`, or an undefined stroke where it would not fit the saved limit.
fn within_saved_limit(data: StrokeData) -> StrokeData {
    if fits_saved_limit(&data) {
        data
    } else {
        StrokeData::default()
    }
}

/// A number in an exact journal entry. A rename would find the name `e` in
/// `1e-7`.
fn saved_number(v: f64) -> String {
    if v.is_nan() {
        "NaN".into()
    } else if v.is_infinite() {
        if v > 0.0 { "Infinity" } else { "-Infinity" }.into()
    } else {
        format!("{v:?}").replace('e', "E")
    }
}

/// A stroke number as the reference writes it in a value string or a saved
/// file: `0.0000E0`, five significant digits rounded half up from the
/// exact binary value (Java's `DecimalFormat`).
pub fn reference_number(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "\u{221e}" } else { "-\u{221e}" }.into();
    }
    let sign = if v.is_sign_negative() { "-" } else { "" };
    if v == 0.0 {
        return format!("{sign}0.0000E0");
    }
    // `format!` rounds the exact value too and differs on a tie alone, where
    // it takes the even digit. A tie is a value of six digits that ends in 5.
    let shortest = format!("{:e}", v.abs());
    let digits = shortest.split('e').next().unwrap_or_default();
    if digits.len() != 7 || !digits.ends_with('5') {
        return format!("{sign}{}", format!("{:.4e}", v.abs()).replace('e', "E"));
    }
    // The exact decimal expansion: a double has at most 767 significant
    // digits.
    let exact = format!("{:.800e}", v.abs());
    let (mantissa, exponent) = exact.split_once('e').expect("scientific");
    let mut exponent: i32 = exponent.parse().expect("exponent");
    let digits: Vec<u8> = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    let mut kept: Vec<u8> = digits[..5].to_vec();
    if digits[5] >= 5 {
        let mut i = 4;
        loop {
            if kept[i] < 9 {
                kept[i] += 1;
                break;
            }
            kept[i] = 0;
            if i == 0 {
                kept.insert(0, 1);
                kept.truncate(5);
                exponent += 1;
                break;
            }
            i -= 1;
        }
    }
    let text: String = kept.iter().map(|d| char::from(b'0' + d)).collect();
    format!("{sign}{}.{}E{exponent}", &text[..1], &text[1..])
}

/// `v` once it was written with [`reference_number`] and read again.
fn file_number(v: f64) -> f64 {
    if v.is_finite() {
        reference_number(v).parse().unwrap_or(v)
    } else {
        v
    }
}

/// The saved coordinates of a stroke, `x,y,code,...` without spaces: the
/// value of the `strokeBezierCoords` tag, with five significant digits.
pub fn saved_coords(data: &StrokeData) -> String {
    let mut coords = String::new();
    for (index, point) in data.points.iter().enumerate() {
        if index != 0 {
            coords.push(',');
        }
        if point.is_defined() {
            write!(
                coords,
                "{},{},{}",
                reference_number(point.x),
                reference_number(point.y),
                point.segment.code()
            )
            .expect("formatting into a string");
        } else {
            coords.push_str("NaN,NaN,0");
        }
    }
    coords
}

/// The numbers of a `strokeBezierCoords` value, split at commas as the
/// reference reader does (trailing empty fields are dropped).
pub fn parse_saved_coords(text: &str) -> Result<Vec<f64>, String> {
    parse_coords(text, MAX_SAVED_COORDS_BYTES)
}

fn parse_coords(text: &str, limit: usize) -> Result<Vec<f64>, String> {
    if text.len() > limit {
        return Err(format!(
            "saved stroke coordinates are longer than {limit} bytes"
        ));
    }
    let mut fields: Vec<&str> = text.split(',').collect();
    while fields.last().is_some_and(|f| f.is_empty()) {
        fields.pop();
    }
    fields
        .iter()
        .map(|f| {
            let f = f.trim();
            match f {
                "Infinity" | "+Infinity" | "∞" => Ok(f64::INFINITY),
                "-Infinity" | "-∞" => Ok(f64::NEG_INFINITY),
                "NaN" | "+NaN" | "-NaN" => Ok(f64::NAN),
                _ if f
                    .bytes()
                    .any(|b| b.is_ascii_alphabetic() && !matches!(b, b'e' | b'E')) =>
                {
                    Err(format!("`{f}` is not a saved stroke number"))
                }
                _ => f
                    .parse()
                    .map_err(|_| format!("`{f}` is not a saved stroke number")),
            }
        })
        .collect()
}

/// The name of the journal form that restores the points of a stroke as
/// they are, without the breaks of the file reader (see
/// [`StrokeData::from_raw_triplets`]).
pub const RAW_SAVED_STROKE: &str = "$penStrokeRaw";

/// The coordinates of a saved stroke literal, `$penStroke(...)` or
/// `$penStrokeRaw(...)`, and whether it is the raw form; `None` for any
/// other text.
pub fn saved_stroke_literal(text: &str) -> Option<(&str, bool)> {
    let (rest, raw) = match text.strip_prefix(RAW_SAVED_STROKE) {
        Some(rest) => (rest, true),
        None => (text.strip_prefix("$penStroke")?, false),
    };
    let coords = rest.strip_prefix('(')?.strip_suffix(')')?;
    Some((coords, raw))
}

/// The journal line that restores a stroke without rounding its points.
///
/// A stroke the file reader would give back unchanged keeps the form
/// `$penStroke(...)`. Any other one is the live shape of the reference's
/// pen (112919f): `GeoLocusStroke.addSegment` leaves a move and a line with
/// no break after them, and the next gesture is appended without one. Read
/// as `$penStroke` it would get the breaks of `setBezierCoords`, so it is
/// written as `$penStrokeRaw(...)`, which adds nothing: a replay, an undo
/// and a snapshot restore the points the gesture made, and the file written
/// before a reopen holds them as the reference's does.
pub fn saved_definition(data: &StrokeData) -> String {
    if data.defined {
        let coords = data
            .triplets()
            .into_iter()
            .map(saved_number)
            .collect::<Vec<_>>();
        let form = if data.reloads_unchanged() {
            "$penStroke"
        } else {
            RAW_SAVED_STROKE
        };
        format!("{form}({})", coords.join(", "))
    } else {
        "PenStroke()".into()
    }
}

/// The largest number of input points one stroke smooths; a longer input
/// makes an undefined stroke instead of unbounded work. Its smoothing could
/// not fit [`MAX_SAVED_COORDS_BYTES`] anyway.
pub const MAX_STROKE_POINTS: usize = 100_000;

/// The smallest turn, in radians, that makes a piece curved.
const MIN_CURVE_ANGLE: f64 = std::f64::consts::PI / 60.0;
/// The longest piece, in pixels, that is not subdivided.
const MAX_SEGMENT_PIXELS: f64 = 50.0;
/// Neighbours closer than this many pixels in both directions are averaged.
const CLOSE_PIXELS: f64 = 4.0;

/// The window the smoothing measures pixels in: the origin and scales of
/// the graphics view.
#[derive(Clone, Copy, Debug)]
pub struct StrokeView {
    x_zero: f64,
    y_zero: f64,
    x_scale: f64,
    y_scale: f64,
}

impl StrokeView {
    /// The view with the origin at `(x_zero, y_zero)` pixels and the scales
    /// in pixels per unit.
    pub fn new(x_zero: f64, y_zero: f64, x_scale: f64, y_scale: f64) -> Self {
        Self {
            x_zero,
            y_zero,
            x_scale,
            y_scale,
        }
    }

    /// The current view of the construction.
    pub fn of(c: &Construction) -> Self {
        let [xmin, _, _, ymax, x_scale, y_scale] = c.view();
        Self {
            x_zero: -xmin * x_scale,
            y_zero: ymax * y_scale,
            x_scale,
            y_scale,
        }
    }

    fn close(&self, a: StrokePoint, b: StrokePoint) -> bool {
        let sx = |x: f64| self.x_zero + x * self.x_scale;
        let sy = |y: f64| self.y_zero - y * self.y_scale;
        (sx(a.x) - sx(b.x)).abs() < CLOSE_PIXELS && (sy(a.y) - sy(b.y)).abs() < CLOSE_PIXELS
    }
}

/// The smoothed stroke of the input points (a non-finite `x` separates
/// subpaths). Long cubic pieces are subdivided once and the result is
/// smoothed again.
pub(crate) fn smooth(input: &[(f64, f64)], view: StrokeView) -> Vec<StrokePoint> {
    let data: Vec<_> = input
        .iter()
        .map(|&(x, y)| StrokePoint::new(x, y, Segment::Line))
        .collect();
    let points = append(&data, view);
    let dense = denser(&points, (1.0 / view.x_scale) * MAX_SEGMENT_PIXELS);
    if dense.len() > data.len() {
        append(&dense, view)
    } else {
        points
    }
}

/// The stroke of saved vertices (`<strokeCoords>`, `x, y` pairs, a lone
/// last number left out) smoothed in `view` as the reference reader does
/// (`appendVertexPointArray`). `None` when a subpath of three or more
/// points needs a view and there is none; an undefined stroke where the
/// result would not fit the saved limit.
pub fn smooth_saved_vertices(numbers: &[f64], view: Option<StrokeView>) -> Option<StrokeData> {
    let input: Vec<(f64, f64)> = numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[x, y]| (x, y))
        .collect();
    let data: Vec<_> = input
        .iter()
        .map(|&(x, y)| StrokePoint::new(x, y, Segment::Line))
        .collect();
    let mut index = 0;
    let mut needs_view = false;
    while index < data.len() {
        let size = part(&data, index);
        needs_view |= size >= 3;
        index += size.max(1);
    }
    let view = match view {
        Some(view) if view.x_scale > 0.0 && view.y_scale > 0.0 => view,
        // a view of no size cannot change pieces of fewer than three points
        _ if !needs_view => StrokeView::new(0.0, 0.0, 1.0, 1.0),
        _ => return None,
    };
    Some(within_saved_limit(StrokeData {
        points: Arc::new(smooth(&input, view)),
        defined: true,
    }))
}

/// The length of the subpath that starts at `index`: up to the first break
/// or the next move.
fn part(data: &[StrokePoint], index: usize) -> usize {
    data.iter()
        .skip(index)
        .enumerate()
        .take_while(|(i, p)| p.is_defined() && (p.segment != Segment::Move || *i == 0))
        .count()
}

fn trailing_break(points: &mut Vec<StrokePoint>) {
    if points.last().is_some_and(StrokePoint::is_defined) {
        points.push(StrokePoint::BREAK);
    }
}

fn append(data: &[StrokePoint], view: StrokeView) -> Vec<StrokePoint> {
    let mut out = Vec::with_capacity(data.len() * 3 + 2);
    let mut index = 0;
    while index <= data.len() {
        let size = part(data, index);
        if size != 0 {
            out.push(data[index].with(Segment::Move));
            if size < 3 {
                // one point draws a line to itself, two a plain segment
                out.push(data[index + size - 1].with(Segment::Line));
            } else {
                curve(&mut out, &data[index..index + size], view);
            }
        }
        if index < data.len() {
            trailing_break(&mut out);
        }
        index += size.max(1);
    }
    out
}

/// Appends the pieces through the points of one subpath of at least three
/// points: cubic where a control point turns away from the chord, straight
/// otherwise.
fn curve(out: &mut Vec<StrokePoint>, stroke: &[StrokePoint], view: StrokeView) {
    let averaged;
    let stroke = if stroke.len() > 9 {
        averaged = average_close(stroke, view);
        &averaged[..]
    } else {
        stroke
    };
    let [x1, y1, x2, y2] = control_points(stroke);
    for i in 1..stroke.len() {
        let c1 = StrokePoint::new(x1[i - 1], y1[i - 1], Segment::Control);
        let c2 = StrokePoint::new(x2[i - 1], y2[i - 1], Segment::Control);
        let (start, end) = (stroke[i - 1], stroke[i]);
        if turn(start, c1, end) > MIN_CURVE_ANGLE || turn(start, c2, end) > MIN_CURVE_ANGLE {
            out.extend([c1, c2, end.with(Segment::Curve)]);
        } else {
            out.push(end.with(Segment::Line));
        }
    }
}

/// `pi` minus the angle at `b` between `a` and `c`; `NaN` for a coincident
/// point.
fn turn(a: StrokePoint, b: StrokePoint, c: StrokePoint) -> f64 {
    let (dx1, dy1) = (a.x - b.x, a.y - b.y);
    let (dx2, dy2) = (c.x - b.x, c.y - b.y);
    std::f64::consts::PI - ((dx1 * dx2 + dy1 * dy2) / dx1.hypot(dy1) / dx2.hypot(dy2)).acos()
}

/// Replaces pairs of points that are close on screen by their midpoint;
/// the first and the last two points stay.
fn average_close(stroke: &[StrokePoint], view: StrokeView) -> Vec<StrokePoint> {
    let mut out = Vec::with_capacity(stroke.len());
    out.push(stroke[0]);
    let end = stroke.len();
    let mut i = 1;
    while i < end {
        if i + 2 < end && view.close(stroke[i], stroke[i + 1]) {
            let (a, b) = (stroke[i], stroke[i + 1]);
            out.push(StrokePoint::new(
                (a.x + b.x) / 2.0,
                (a.y + b.y) / 2.0,
                Segment::Line,
            ));
            i += 1;
        } else {
            out.push(stroke[i]);
        }
        i += 1;
    }
    out
}

/// The two control points of each piece of the smooth curve through the
/// points: the tridiagonal system of equal first and second derivatives at
/// the inner points, solved with the Thomas algorithm.
fn control_points(stroke: &[StrokePoint]) -> [Vec<f64>; 4] {
    let n = stroke.len() - 1;
    let (mut a, mut b, mut c) = (vec![1.0; n], vec![4.0; n], vec![1.0; n]);
    let (mut rx, mut ry) = (vec![0.0; n], vec![0.0; n]);
    a[0] = 0.0;
    b[0] = 2.0;
    c[0] = 1.0;
    rx[0] = stroke[0].x + 2.0 * stroke[1].x;
    ry[0] = stroke[0].y + 2.0 * stroke[1].y;
    for i in 1..n - 1 {
        rx[i] = 4.0 * stroke[i].x + 2.0 * stroke[i + 1].x;
        ry[i] = 4.0 * stroke[i].y + 2.0 * stroke[i + 1].y;
    }
    a[n - 1] = 2.0;
    b[n - 1] = 7.0;
    c[n - 1] = 0.0;
    rx[n - 1] = 8.0 * stroke[n - 1].x + stroke[n].x;
    ry[n - 1] = 8.0 * stroke[n - 1].y + stroke[n].y;
    for i in 1..n {
        let m = a[i] / b[i - 1];
        b[i] -= m * c[i - 1];
        rx[i] -= m * rx[i - 1];
        ry[i] -= m * ry[i - 1];
    }
    let (mut x1, mut y1) = (vec![0.0; n], vec![0.0; n]);
    x1[n - 1] = rx[n - 1] / b[n - 1];
    y1[n - 1] = ry[n - 1] / b[n - 1];
    for i in (0..n - 1).rev() {
        x1[i] = (rx[i] - c[i] * x1[i + 1]) / b[i];
        y1[i] = (ry[i] - c[i] * y1[i + 1]) / b[i];
    }
    let (mut x2, mut y2) = (vec![0.0; n], vec![0.0; n]);
    for i in 0..n - 1 {
        x2[i] = 2.0 * stroke[i + 1].x - x1[i + 1];
        y2[i] = 2.0 * stroke[i + 1].y - y1[i + 1];
    }
    x2[n - 1] = 0.5 * (stroke[n].x + x1[n - 1]);
    y2[n - 1] = 0.5 * (stroke[n].y + y1[n - 1]);
    [x1, y1, x2, y2]
}

/// The stroke points with every cubic piece longer than `length` replaced
/// by four points on it at equal parameter steps, without control points.
fn denser(points: &[StrokePoint], length: f64) -> Vec<StrokePoint> {
    const PARTS: u32 = 5;
    let mut dense = Vec::with_capacity(points.len() * 2);
    dense.extend(points.first().copied());
    let mut i = 1;
    while i < points.len() {
        let (p0, p1) = (points[i - 1], points[i]);
        if p1.segment == Segment::Control {
            let (p2, p3) = (points[i + 1], points[i + 2]);
            if (p3.x - p0.x).hypot(p3.y - p0.y) > length {
                let xs = cubic(p0.x, p1.x, p2.x, p3.x);
                let ys = cubic(p0.y, p1.y, p2.y, p3.y);
                for sub in 1..PARTS {
                    let t = f64::from(sub) / f64::from(PARTS);
                    dense.push(StrokePoint::new(
                        evaluate(&xs, t),
                        evaluate(&ys, t),
                        Segment::Line,
                    ));
                }
            }
            i += 2;
        } else {
            dense.push(p1);
            i += 1;
        }
    }
    dense
}

/// Power basis coefficients of a cubic Bezier coordinate.
fn cubic(p0: f64, p1: f64, p2: f64, p3: f64) -> [f64; 4] {
    [
        -p0 + 3.0 * p1 - 3.0 * p2 + p3,
        3.0 * p0 - 6.0 * p1 + 3.0 * p2,
        -3.0 * p0 + 3.0 * p1,
        p0,
    ]
}

fn evaluate(b: &[f64; 4], t: f64) -> f64 {
    b[0] * t * t * t + b[1] * t * t + b[2] * t + b[3]
}

/// The most points a stroke can have and still fit
/// [`MAX_SAVED_COORDS_BYTES`] (the count bound of [`fits_saved_limit`]):
/// the eraser neither reads nor builds more.
const MAX_ERASE_POINTS: usize = MAX_SAVED_COORDS_BYTES / 10 + 1;

fn erase_limit() -> String {
    format!("the erased stroke would not fit the saved limit of {MAX_SAVED_COORDS_BYTES} bytes")
}

/// The rectangle of the eraser, with the containment of the reference's
/// `Rectangle2D`: the lower edges belong to it, the upper ones do not, and
/// a point with a `NaN` coordinate is outside.
#[derive(Clone, Copy)]
struct EraseRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl EraseRect {
    fn contains(self, p: StrokePoint) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.width && p.y < self.y + self.height
    }

    /// The edges as `[x1, y1, x2, y2]`, in the order the reference tests
    /// them: lower `y`, upper `y`, lower `x`, upper `x`. Crossings at the
    /// same distance keep this order.
    fn edges(self) -> [[f64; 4]; 4] {
        let (x0, y0) = (self.x, self.y);
        let (x1, y1) = (x0 + self.width, y0 + self.height);
        [
            [x0, y0, x1, y0],
            [x0, y1, x1, y1],
            [x0, y0, x0, y1],
            [x1, y0, x1, y1],
        ]
    }
}

/// `DoubleUtil.isEqual` of two coordinates.
fn coordinates_equal(a: f64, b: f64) -> bool {
    a == b || (a - STANDARD_PRECISION <= b && b <= a + STANDARD_PRECISION)
}

/// Whether `v` is within the span of one coordinate of a segment. A span
/// whose ends agree within the standard precision accepts every value, as
/// the reference does to keep crossings of axis-parallel segments; a `NaN`
/// end of any other span accepts none.
fn in_span(start: f64, v: f64, end: f64) -> bool {
    let (low, high) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    (v <= high && v >= low) || coordinates_equal(start, end)
}

fn on_segment([x1, y1, x2, y2]: [f64; 4], [x, y]: [f64; 2]) -> bool {
    in_span(x1, x, x2) && in_span(y1, y, y2)
}

/// The crossing of the segment from `a` to `b` with an edge: the common
/// point of the two lines where it is on both segments. Lines whose cross
/// product is zero within the standard precision count as parallel, so a
/// very short segment crosses nothing. The terms are combined in the order
/// of the reference, which decides the last bit of a crossing.
fn line_crossing(a: StrokePoint, b: StrokePoint, edge: [f64; 4]) -> Option<[f64; 2]> {
    let (x1, y1, x2, y2) = (a.x, a.y, b.x, b.y);
    let [x3, y3, x4, y4] = edge;
    let d = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if -STANDARD_PRECISION < d && d < STANDARD_PRECISION {
        return None;
    }
    let (stroke, side) = (x1 * y2 - y1 * x2, x3 * y4 - y3 * x4);
    let at = [
        ((x3 - x4) * stroke - (x1 - x2) * side) / d,
        ((y3 - y4) * stroke - (y1 - y2) * side) / d,
    ];
    (on_segment([x1, y1, x2, y2], at) && on_segment(edge, at)).then_some(at)
}

/// Adds the crossings of a cubic piece (power basis `xs`, `ys`) with an
/// edge: the roots of the cubic that the line of the edge makes of the
/// piece, by `EquationSolver.solveCubicS` at the maximal precision and in
/// its order, strictly inside the piece and on the edge. A double root is
/// two crossings, as the solver reports it.
#[allow(clippy::manual_range_contains)]
fn cubic_crossings(out: &mut Vec<[f64; 2]>, xs: &[f64; 4], ys: &[f64; 4], edge: [f64; 4]) {
    let [x1, y1, x2, y2] = edge;
    let (a, b) = (y2 - y1, x1 - x2);
    let c = x1 * (y1 - y2) + y1 * (x2 - x1);
    let (roots, count) = solve_cubic(
        [
            a * xs[3] + b * ys[3] + c,
            a * xs[2] + b * ys[2],
            a * xs[1] + b * ys[1],
            a * xs[0] + b * ys[0],
        ],
        MAX_PRECISION,
    );
    for &t in &roots[..count] {
        // written as the two comparisons of the reference: a `NaN` root is
        // not refused here but by the edge test of its point
        if t < MAX_PRECISION || t > 1.0 - MAX_PRECISION {
            continue;
        }
        let at = [evaluate(xs, t), evaluate(ys, t)];
        if on_segment(edge, at) {
            out.push(at);
        }
    }
}

/// Java's `Double.compare` for squared distances: `NaN` is the largest.
fn compare_distances(a: f64, b: f64) -> std::cmp::Ordering {
    a.partial_cmp(&b)
        .unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
}

/// Whether two point lists draw and save the same: breaks match breaks
/// whatever they hold, other points match in their code and coordinates.
/// `NaN` matches `NaN`, so that an untouched stroke with an undefined `y`
/// is not reported as changed for ever.
fn same_points(a: &[StrokePoint], b: &[StrokePoint]) -> bool {
    let same = |u: f64, v: f64| u == v || (u.is_nan() && v.is_nan());
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| match (p.is_defined(), q.is_defined()) {
                (true, true) => p.segment == q.segment && same(p.x, q.x) && same(p.y, q.y),
                (false, false) => true,
                _ => false,
            })
}

/// The points of a stroke outside `rect` (`GeoLocusStroke.deletePart`).
///
/// Every anchor (a point that is neither a break nor a control point) is
/// kept when it is outside, and decides with the next anchor what its piece
/// leaves behind:
/// - both inside: nothing, or the part between two crossings as a subpath
///   of its own (the piece left the rectangle and came back);
/// - leaving: a new subpath from the first crossing, or from the anchor
///   itself when no crossing is found;
/// - entering: a line to the first crossing and a break, or the whole piece
///   when no crossing is found (the next anchor is on the edge);
/// - both outside: with exactly two crossings a line to the first, a break
///   and a move to the second; otherwise the piece stays.
///
/// The control points of a piece are kept only when both its anchors are
/// outside and it crosses nothing; the end of a cubic piece that lost them
/// becomes the end of a line. They wait in `controls` until an anchor
/// outside takes them, as in the reference, also across breaks.
fn erase(points: &[StrokePoint], rect: EraseRect) -> Result<Vec<StrokePoint>, String> {
    // the reference reads past the end of such a stroke and fails
    let unfinished = || "the stroke ends inside a cubic piece".to_string();
    let edges = rect.edges();
    let mut kept: Vec<StrokePoint> = Vec::with_capacity(points.len() + 8);
    let mut controls: Vec<StrokePoint> = Vec::new();
    let mut skip_controls = false;
    let mut crossings: Vec<[f64; 2]> = Vec::with_capacity(12);
    for (i, &current) in points.iter().enumerate() {
        if !current.is_defined() {
            continue;
        }
        if current.segment == Segment::Control {
            if !skip_controls {
                controls.push(current);
            }
            continue;
        }
        if kept.len() > MAX_ERASE_POINTS {
            return Err(erase_limit());
        }
        let inside = rect.contains(current);
        if !inside {
            let straight = current.segment == Segment::Curve && controls.is_empty();
            kept.append(&mut controls);
            kept.push(if straight {
                current.with(Segment::Line)
            } else {
                current
            });
        }

        // the piece that starts here: cubic when a control point follows
        let Some(&follower) = points.get(i + 1) else {
            trailing_break(&mut kept);
            continue;
        };
        let curved = follower.segment == Segment::Control;
        let next = match points.get(i + 3) {
            Some(&end) if curved => end,
            _ => follower,
        };
        if !next.is_defined() {
            trailing_break(&mut kept);
            continue;
        }
        let next_inside = rect.contains(next);

        crossings.clear();
        if curved {
            let (Some(&second), Some(&end)) = (points.get(i + 2), points.get(i + 3)) else {
                return Err(unfinished());
            };
            let xs = cubic(current.x, follower.x, second.x, end.x);
            let ys = cubic(current.y, follower.y, second.y, end.y);
            for edge in edges {
                cubic_crossings(&mut crossings, &xs, &ys, edge);
            }
        } else {
            crossings.extend(
                edges
                    .into_iter()
                    .filter_map(|edge| line_crossing(current, next, edge)),
            );
        }
        // a stable sort, like the reference's: equal distances keep the
        // order of the edges
        let distance = |p: &[f64; 2]| {
            let (dx, dy) = (current.x - p[0], current.y - p[1]);
            dx * dx + dy * dy
        };
        crossings.sort_by(|p, q| compare_distances(distance(p), distance(q)));
        skip_controls = inside || next_inside || !crossings.is_empty();

        let at = |[x, y]: [f64; 2], segment| StrokePoint::new(x, y, segment);
        match (inside, next_inside, crossings.as_slice()) {
            (true, true, &[first, second]) => {
                trailing_break(&mut kept);
                kept.push(at(first, Segment::Move));
                kept.push(at(second, Segment::Line));
                trailing_break(&mut kept);
            }
            (true, false, &[]) => kept.push(current.with(Segment::Move)),
            (true, false, &[first, ..]) => {
                trailing_break(&mut kept);
                kept.push(at(first, Segment::Move));
            }
            (false, true, &[]) => {
                if next.segment == Segment::Curve {
                    // the two points before the end, whatever they are
                    let Some(&second) = points.get(i + 2) else {
                        return Err(unfinished());
                    };
                    kept.extend([follower, second]);
                }
                kept.push(next);
            }
            (false, true, &[first, ..]) => {
                kept.push(at(first, Segment::Line));
                trailing_break(&mut kept);
            }
            (false, false, &[first, second]) => {
                kept.push(at(first, Segment::Line));
                trailing_break(&mut kept);
                kept.push(at(second, Segment::Move));
            }
            _ => {}
        }
    }
    Ok(kept)
}

/// The most control points the copies of strokes in another view have
/// together.
const MAX_ATTACHED_STROKE_POINTS: usize = 1 << 20;

/// One argument of `PenStroke`, read without resolving any name.
enum Argument {
    Number(f64),
    Point(f64, f64),
}

/// The value of a number literal as the reference parser folds it: signs
/// before a numeral, `?`, `NaN` or `∞`, or one of the unsigned constants.
fn number_literal(text: &str) -> Option<f64> {
    let text = text.trim();
    match text {
        "pi" | "π" => return Some(std::f64::consts::PI),
        "e" => return Some(std::f64::consts::E),
        "°" => return Some(std::f64::consts::PI / 180.0),
        _ => {}
    }
    let mut negative = false;
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if let Some(r) = rest
            .strip_prefix('-')
            .or_else(|| rest.strip_prefix('\u{2212}'))
        {
            negative = !negative;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('+') {
            rest = r;
        } else {
            break;
        }
    }
    let magnitude = match rest {
        "?" | "NaN" => f64::NAN,
        "∞" => f64::INFINITY,
        _ => numeral(rest)?,
    };
    Some(if negative { -magnitude } else { magnitude })
}

/// A decimal numeral: digits with an optional fraction and an optional
/// exponent written with a capital `E`.
fn numeral(text: &str) -> Option<f64> {
    let (mantissa, exponent) = match text.split_once('E') {
        Some((m, e)) => (m, Some(e)),
        None => (text, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    (!(whole.is_empty() && fraction.is_empty()) && digits(whole) && digits(fraction) && exponent_ok)
        .then(|| text.parse().ok())
        .flatten()
}

/// A coordinate of a point literal: evaluated without the construction's
/// objects, so a coordinate that reads a name is undefined.
fn coordinate(empty: &Construction, text: &str) -> f64 {
    crate::expr::argument_number(empty, text).unwrap_or(f64::NAN)
}

/// A point literal `(x, y)` or `(r; theta)`, whose two coordinates are
/// taken as they are written.
fn point_literal(empty: &Construction, text: &str) -> Option<(f64, f64)> {
    let inner = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let mut depth = 0usize;
    let mut cut = None;
    for (i, ch) in inner.char_indices() {
        match ch {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth = depth.checked_sub(1)?,
            ',' | ';' if depth == 0 => {
                if cut.is_some() {
                    return None;
                }
                cut = Some(i);
            }
            _ => {}
        }
    }
    let Some(at) = cut else {
        // `((x, y))`: grouping brackets around a point literal
        return point_literal(empty, inner);
    };
    Some((
        coordinate(empty, &inner[..at]),
        coordinate(empty, &inner[at + 1..]),
    ))
}

fn argument(empty: &Construction, text: &str) -> Option<Argument> {
    if let Some(v) = number_literal(text) {
        return Some(Argument::Number(v));
    }
    point_literal(empty, text).map(|(x, y)| Argument::Point(x, y))
}

/// The input points of `PenStroke(args)`: point literals, or consecutive
/// number literals read as coordinate pairs.
pub(crate) fn input_points(args: &[&str]) -> Result<Vec<(f64, f64)>, String> {
    let args = match args {
        [""] => &[][..],
        _ => args,
    };
    let empty = Construction::new();
    let illegal = |arg: &str| format!("illegal argument of `PenStroke`: `{arg}`");
    let mut points = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        match argument(&empty, args[i]) {
            Some(Argument::Number(x)) if i + 1 < args.len() => {
                // the next argument is evaluated as a number, whatever it is
                let next = args[i + 1];
                let y = number_literal(next).unwrap_or_else(|| coordinate(&empty, next));
                points.push((x, y));
                i += 1;
            }
            Some(Argument::Point(x, y)) => points.push((x, y)),
            _ => return Err(illegal(args[i])),
        }
        i += 1;
    }
    Ok(points)
}

impl Construction {
    /// Maps the stored control points of an attached stroke with its view.
    pub(crate) fn update_attached_stroke(&mut self, id: Id, source: Id, matrix: Id) -> Value {
        let transform = self
            .elements(matrix)
            .and_then(super::vector::matrix::Matrix::read);
        let source = self.stroke(source).filter(|stroke| stroke.defined).cloned();
        let stroke = self.strokes.entry(id).or_default();
        self.attached_stroke_points -= stroke.points.len();
        self.cut_strokes.remove(&id);
        let remaining = MAX_ATTACHED_STROKE_POINTS.saturating_sub(self.attached_stroke_points);
        if let (Some(source), Some(transform)) =
            (source.filter(|s| s.points.len() <= remaining), transform)
        {
            let points = Arc::make_mut(&mut stroke.points);
            points.clear();
            crate::expr::charge(source.points.len() as u64);
            points.extend(source.points.iter().map(|&point| {
                if !point.is_defined() {
                    return point;
                }
                let (x, y, z) = transform.curve_coordinates((point.x, point.y), 1.0);
                StrokePoint {
                    x: x / z,
                    y: y / z,
                    ..point
                }
            }));
            stroke.defined = true;
            self.attached_stroke_points += points.len();
        } else {
            *stroke = StrokeData::default();
        }
        stroke.value()
    }

    /// The stroke and the matrix that make the stroke `id`, which has no
    /// points of its own (`AttachCopyToView`).
    fn copied_stroke(&self, id: Id) -> Option<(Id, Id)> {
        match self.def(id) {
            Def::Vector(VectorDef::ApplyMatrix {
                matrix,
                src,
                kind: Kind::PenStroke,
            }) => Some((src, matrix)),
            _ => None,
        }
    }

    /// Leaves `points` of the copy of a stroke. The reference changes the
    /// points of the object alone (`GeoLocusStroke.deletePart`), so the
    /// definition stays and its next computation makes the copy whole again.
    pub fn cut_stroke_copy(&mut self, id: Id, points: StrokeData) -> bool {
        if self.copied_stroke(id).is_none() {
            return false;
        }
        let whole = self.stroke(id).map_or(0, |stroke| stroke.points.len());
        let others = self.attached_stroke_points - whole;
        if others + points.points.len() > MAX_ATTACHED_STROKE_POINTS {
            return false;
        }
        self.attached_stroke_points = others + points.points.len();
        self.strokes.insert(id, points);
        self.cut_strokes.insert(id);
        self.publish_stroke(id);
        true
    }

    /// Computes the copy of a stroke again, with all its points.
    pub fn update_stroke_copy(&mut self, id: Id) -> bool {
        let Some((source, matrix)) = self.copied_stroke(id) else {
            return false;
        };
        self.update_attached_stroke(id, source, matrix);
        self.publish_stroke(id);
        true
    }

    /// The copies of strokes that were cut and not computed since.
    pub fn cut_stroke_copies(&self) -> impl Iterator<Item = Id> + '_ {
        self.cut_strokes.iter().copied()
    }

    /// The cuts of copies as they are now, with the names of the copies.
    pub fn stroke_cuts(&self) -> Vec<(String, StrokeData)> {
        self.cut_stroke_copies()
            .filter_map(|id| Some((self.label(id).to_owned(), self.stroke(id)?.clone())))
            .collect()
    }

    /// Makes `cuts` the only cuts of copies: every other copy is whole.
    pub fn set_stroke_cuts(&mut self, cuts: &[(String, StrokeData)]) {
        for id in self.cut_stroke_copies().collect::<Vec<_>>() {
            self.update_stroke_copy(id);
        }
        for (label, points) in cuts {
            if let Some(id) = self.id(label) {
                self.cut_stroke_copy(id, points.clone());
            }
        }
    }

    /// Cuts the copies that are cut in `old`: a journal that is played again
    /// does not have the cuts, and the reference computed nothing. The copy
    /// of another stroke is a new one.
    pub fn carry_cut_strokes_from(&mut self, old: &Self) {
        let source = |c: &Self, id| {
            let (source, _) = c.copied_stroke(id)?;
            Some(c.stroke(source)?.points.clone())
        };
        for cut in old.cut_stroke_copies() {
            let Some(copy) = self.id(old.label(cut)) else {
                continue;
            };
            let same = source(self, copy)
                .zip(source(old, cut))
                .is_some_and(|(a, b)| same_points(&a, &b));
            if let Some(points) = old.stroke(cut).filter(|_| same) {
                self.cut_stroke_copy(copy, points.clone());
            }
        }
    }

    /// The frozen points of the pen stroke `id`; `None` for any other object.
    pub fn stroke(&self, id: Id) -> Option<&StrokeData> {
        self.strokes.get(&id)
    }

    /// Adds a pen stroke with the given points, as `PenStroke` freezes
    /// them or a saved file restores them.
    pub fn add_stroke(&mut self, label: &str, data: StrokeData) -> Result<Id, String> {
        let id = Id(self.len());
        self.strokes.insert(id, data);
        self.add(label, Def::PenStroke)
            .inspect_err(|_| {
                self.strokes.remove(&id);
            })
            .map_err(|e| e.to_string())
    }

    /// `$penStroke(x, y, code, ...)`: a stroke restored from its saved
    /// points, read as the reference reader reads `strokeBezierCoords`.
    pub fn add_saved_stroke(&mut self, label: &str, args: &[&str]) -> Result<Id, String> {
        let args = match args {
            [""] => &[][..],
            _ => args,
        };
        self.add_saved_stroke_coords(label, &args.join(","))
    }

    /// The same reader for an anonymous attachment, before splitting a
    /// potentially long sequence of triplets into individual arguments.
    pub(super) fn add_saved_stroke_coords(
        &mut self,
        label: &str,
        coords: &str,
    ) -> Result<Id, String> {
        let numbers = parse_coords(coords, MAX_JOURNAL_COORDS_BYTES)?;
        // breaks the reader adds can make the points a little longer
        self.add_stroke(
            label,
            within_saved_limit(StrokeData::from_triplets(&numbers)),
        )
    }

    /// `$penStrokeRaw(x, y, code, ...)`: a stroke of the pen restored with
    /// exactly its points, within the same limits as `$penStroke`.
    pub fn add_raw_saved_stroke(&mut self, label: &str, args: &[&str]) -> Result<Id, String> {
        let args = match args {
            [""] => &[][..],
            _ => args,
        };
        self.add_raw_saved_stroke_coords(label, &args.join(","))
    }

    /// The raw reader for coordinates that are not split into arguments yet.
    pub(super) fn add_raw_saved_stroke_coords(
        &mut self,
        label: &str,
        coords: &str,
    ) -> Result<Id, String> {
        let numbers = parse_coords(coords, MAX_JOURNAL_COORDS_BYTES)?;
        self.add_stroke(
            label,
            within_saved_limit(StrokeData::from_raw_triplets(&numbers)),
        )
    }

    /// `PenStroke(args)`: smooths the points of the arguments in the
    /// current view and adds the frozen stroke.
    pub fn add_pen_stroke(&mut self, label: &str, args: &[&str]) -> Result<Id, String> {
        let count = match args {
            [""] => 0,
            _ => args.len(),
        };
        if count > 2 * MAX_STROKE_POINTS {
            return self.add_stroke(label, StrokeData::default());
        }
        let input = input_points(args)?;
        self.add_stroke_of_points(label, &input)
    }

    /// Adds the stroke `AlgoLocusStroke` smooths from `input` in the view.
    pub(crate) fn add_stroke_of_points(
        &mut self,
        label: &str,
        input: &[(f64, f64)],
    ) -> Result<Id, String> {
        let data = if input.is_empty() {
            StrokeData::default()
        } else {
            within_saved_limit(StrokeData {
                points: Arc::new(smooth(input, StrokeView::of(self))),
                defined: true,
            })
        };
        self.add_stroke(label, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `CmdPolyLine.genericPolyline`: with a true flag the point literals,
    /// each coordinate evaluated, make the stroke `PenStroke` makes of the
    /// same points (`stroke` golden group); a named point is no literal and
    /// the reference fails on it.
    #[test]
    fn polyline_with_a_true_flag_is_the_pen_stroke_of_its_literals() {
        let c = crate::script::load(
            "a = 2\nt = true\n\
             p = PolyLine((0, 0), (a, 1), (3, 3), (5, 2), true)\n\
             r = PolyLine((0, 0), (2, 1), (3, 3), (5, 2), t)\n\
             q = PenStroke((0, 0), (2, 1), (3, 3), (5, 2))",
        )
        .unwrap();
        let data = |label: &str| c.stroke(c.id(label).unwrap()).unwrap();
        assert!(data("q").defined && !data("q").points.is_empty());
        // the closing point is NaN: compare the printed points
        let stroke = |label: &str| format!("{:?}", data(label));
        assert_eq!(stroke("p"), stroke("q"));
        assert_eq!(stroke("r"), stroke("q"));
        assert_eq!(c.kind(c.id("p").unwrap()), crate::kernel::Kind::PenStroke);
        assert!(crate::script::load(
            "A = (0, 0)\nB = (1, 1)\nC = (2, 0)\np = PolyLine(A, B, C, true)"
        )
        .is_err());
        assert!(crate::script::load("p = PolyLine((0, 0), B, true)").is_err());
    }

    #[test]
    fn number_literals_follow_the_folded_forms() {
        assert_eq!(number_literal("--1"), Some(1.0));
        assert_eq!(number_literal("- 1"), Some(-1.0));
        assert_eq!(number_literal("1E1"), Some(10.0));
        assert_eq!(number_literal(".5"), Some(0.5));
        assert_eq!(number_literal("1."), Some(1.0));
        assert!(number_literal("-0").is_some_and(|v| v == 0.0 && v.is_sign_negative()));
        assert_eq!(number_literal("-∞"), Some(f64::NEG_INFINITY));
        for refused in [
            "-e",
            "-pi",
            "1e-2",
            "1/2",
            "2^2",
            "1°",
            "undefined",
            "",
            "-",
            "E1",
        ] {
            assert_eq!(number_literal(refused), None, "{refused}");
        }
    }

    #[test]
    fn a_lone_last_number_is_refused() {
        assert!(input_points(&["1", "2", "3"]).is_err());
        assert_eq!(input_points(&["1", "2"]).unwrap(), vec![(1.0, 2.0)]);
        assert!(input_points(&[""]).unwrap().is_empty());
    }

    #[test]
    fn the_drawing_follows_the_reference_path_rules() {
        // a finite point after a gap starts a subpath whatever its code
        let data = StrokeData::from_triplets(&[
            0.0,
            0.0,
            1.0,
            1.0,
            f64::NAN,
            0.0,
            2.0,
            0.0,
            0.0,
            3.0,
            0.0,
            0.0,
        ]);
        assert_eq!(
            data.runs(4),
            vec![vec![(0.0, 0.0)], vec![(2.0, 0.0), (3.0, 0.0)]]
        );
        // one control point makes a quadratic piece
        let quad = StrokeData::from_triplets(&[0.0, 0.0, 1.0, 1.0, 2.0, 4.0, 2.0, 0.0, 3.0]);
        assert_eq!(
            quad.path(),
            vec![
                PathOp::Move([0.0, 0.0]),
                PathOp::Quad([1.0, 2.0], [2.0, 0.0])
            ]
        );
        assert_eq!(quad.runs(2)[0][1], (1.0, 1.0));
    }

    #[test]
    fn a_stroke_that_would_not_fit_a_saved_file_is_undefined() {
        let mut c = Construction::new();
        let args: Vec<String> = (0..4000)
            .map(|i| format!("({}, {})", f64::from(i) * 1.37, f64::from(i % 2) * 1.91))
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let id = c.add_pen_stroke("s", &args).unwrap();
        assert!(!c.value(id).is_defined());
        let small = c.add_pen_stroke("t", &args[..400]).unwrap();
        let stroke = c.stroke(small).unwrap();
        assert!(stroke.defined && saved_coords(stroke).len() <= MAX_SAVED_COORDS_BYTES);
        // the journal form of a stroke that fits is read back
        let line = saved_definition(stroke);
        let (_, coords) = crate::script::split_call(&line).unwrap();
        assert!(c.add_saved_stroke("u", &coords).is_ok());
        assert!(parse_saved_coords(&"0,".repeat(MAX_SAVED_COORDS_BYTES)).is_err());
    }

    #[test]
    fn a_long_stroke_is_rounded_in_xml_and_stays_exact_in_the_journal() {
        let mut c = Construction::new();
        let points: Vec<_> = (0..2500)
            .map(|i| (f64::from(i) * 1.37, f64::from(i % 2) * 1.91))
            .collect();
        let id = c.add_stroke_of_points("s", &points).unwrap();
        let stroke = c.stroke(id).unwrap().clone();
        assert!(stroke.defined);
        assert!(saved_coords(&stroke).len() <= MAX_SAVED_COORDS_BYTES);
        let definition = saved_definition(&stroke);
        assert!(definition.len() > MAX_SAVED_COORDS_BYTES);
        crate::script::exec(&mut c, &format!("t = {definition}")).unwrap();
        let restored = c.stroke(c.id("t").unwrap()).unwrap();
        assert!(stroke
            .triplets()
            .iter()
            .zip(restored.triplets())
            .all(|(original, loaded)| original.to_bits() == loaded.to_bits()));
        assert_eq!(stroke.points.len(), restored.points.len());
    }

    #[test]
    fn xml_rounds_the_coordinates_and_keeps_segment_codes() {
        let stroke = StrokeData::from_triplets(&[125.125, -0.0, 1.0, 1.23454, 2.0, 0.0]);
        assert_eq!(
            saved_coords(&stroke),
            "1.2513E2,-0.0000E0,1,1.2345E0,2.0000E0,0,NaN,NaN,0"
        );
    }

    #[test]
    fn saved_triplets_round_trip() {
        let data = StrokeData::from_triplets(&[0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 2.0, 2.0, 1.0]);
        let codes: Vec<_> = data.points.iter().map(|p| p.segment.code()).collect();
        assert_eq!(codes, [1, 0, 0, 1, 0]);
        assert!(!data.points[2].is_defined() && !data.points[4].is_defined());
        let again = StrokeData::from_triplets(&data.triplets());
        assert_eq!(again.points.len(), data.points.len());
    }

    /// Recorded from the reference at 112919f: the pen draws a stroke, its
    /// secondary button cuts it at -2.14 and -1.74, and the undo and the redo
    /// of the cut leave these numbers. A stroke of a click gets its break.
    #[test]
    fn a_stroke_that_is_read_again_has_the_digits_and_the_breaks_of_the_file() {
        let code = |s: Segment| f64::from(s.code());
        let (m, l) = (code(Segment::Move), code(Segment::Line));
        let (k, u) = (code(Segment::Control), code(Segment::Curve));
        let nan = f64::NAN;
        let drawn = [
            [-3.0, 2.0, m],
            [-2.8666666666666667, 2.0, k],
            [-2.6645833333333333, 2.0, k],
            [-2.39375, 2.0, u],
            [-2.140000000000001, 2.0, l],
            [nan, nan, 0.0],
            [-1.7399999999999995, 2.0, m],
            [-1.6687500000000002, 2.0, l],
            [-1.0, 2.0, l],
            [nan, nan, 0.0],
        ];
        let stroke = StrokeData::from_raw_triplets(&drawn.concat());
        let read = stroke.read_again().expect("rounded");
        let read_x = [
            -3.0, -2.8667, -2.6646, -2.3937, -2.14, nan, -1.74, -1.6688, -1.0, nan,
        ];
        let expected: Vec<_> = read_x
            .iter()
            .zip(drawn)
            .map(|(&x, [_, y, code])| x.is_finite().then(|| (x, y, Segment::from_code(code))))
            .collect();
        assert_points(&read, &expected);
        let bits = |data: &StrokeData| -> Vec<u64> {
            data.defined_points().map(|p| p.x.to_bits()).collect()
        };
        let finite = read_x.iter().filter(|x| x.is_finite());
        assert_eq!(
            bits(&read),
            finite.map(|x| x.to_bits()).collect::<Vec<_>>(),
            "the parsed decimals"
        );
        // a second reading changes nothing
        assert!(read.read_again().is_none());
        assert_eq!(saved_coords(&read), saved_coords(&stroke));

        let click = StrokeData::from_raw_triplets(&[1.0, 1.0, m, 1.0, 1.0, l]);
        let read = click.read_again().expect("a break is added");
        assert_points(
            &read,
            &[
                Some((1.0, 1.0, Segment::Move)),
                Some((1.0, 1.0, Segment::Line)),
                None,
            ],
        );
        assert!(read.read_again().is_none());
        assert!(StrokeData::default().read_again().is_none());
    }

    /// Java rounds a tie up, `format!` to the even digit; anything else is
    /// rounded alike.
    #[test]
    fn saved_numbers_round_a_tie_up() {
        for (v, text) in [
            (1.03125, "1.0313E0"),
            (1.00005, "1.0001E0"),
            (-2.0625, "-2.0625E0"),
            (4.03125, "4.0313E0"),
            (8.03125, "8.0313E0"),
            (16.0625, "1.6063E1"),
            (0.500_005, "5.0001E-1"),
            (-2.39375, "-2.3937E0"),
            (99_999.5, "1.0000E5"),
            (123_456.0, "1.2346E5"),
            (100_005.0, "1.0001E5"),
            (5e-324, "4.9407E-324"),
        ] {
            assert_eq!(reference_number(v), text, "{v}");
        }
    }

    const M: Segment = Segment::Move;
    const L: Segment = Segment::Line;

    /// Measured in the reference at 112919f with the real mouse: a click
    /// and a line of the pen save two points, two short gestures in one
    /// stroke four (`addSegment` adds no break), and a short gesture before
    /// or after a long one adds two to its points. The journal form keeps
    /// these shapes; the reader of a file adds the breaks of
    /// `setBezierCoords`, as before.
    #[test]
    fn a_raw_stroke_of_the_pen_keeps_its_shape_in_the_journal() {
        let codes = |data: &StrokeData| -> Vec<Option<u8>> {
            data.points
                .iter()
                .map(|p| p.is_defined().then(|| p.segment.code()))
                .collect()
        };
        // click, line, short-short, short-long, long-short
        let long = [
            0.0,
            0.0,
            1.0,
            0.25,
            0.5,
            4.0,
            0.75,
            0.5,
            4.0,
            1.0,
            0.0,
            3.0,
            2.0,
            0.0,
            0.0,
            f64::NAN,
            f64::NAN,
            0.0,
        ];
        let click = [1.5, -2.0, 1.0, 1.5, -2.0, 0.0];
        let line = [-3.0, 2.0, 1.0, -1.0, 2.25, 0.0];
        let gestures: [(Vec<f64>, usize, usize); 5] = [
            (click.to_vec(), 2, 3),
            (line.to_vec(), 2, 3),
            ([click, line].concat(), 4, 6),
            ([&line[..], &long[..]].concat(), 8, 9),
            ([&long[..], &line[..]].concat(), 8, 9),
        ];
        for (triplets, raw_len, reloaded_len) in gestures {
            let raw = StrokeData::from_raw_triplets(&triplets);
            assert_eq!(raw.points.len(), raw_len, "{triplets:?}");
            assert!(!raw.reloads_unchanged());
            // the file holds the raw points
            assert_eq!(saved_coords(&raw).split(',').count(), 3 * raw_len);

            // the journal restores them to the last bit, and says so again
            let definition = saved_definition(&raw);
            assert!(definition.starts_with("$penStrokeRaw("), "{definition}");
            assert_eq!(
                saved_stroke_literal(&definition).map(|(_, raw)| raw),
                Some(true)
            );
            let mut c = Construction::new();
            crate::script::exec(&mut c, &format!("s = {definition}")).unwrap();
            let id = c.id("s").unwrap();
            let restored = c.stroke(id).unwrap().clone();
            assert_eq!(c.kind(id), crate::kernel::Kind::PenStroke);
            assert_eq!(codes(&restored), codes(&raw));
            assert!(raw
                .triplets()
                .iter()
                .zip(restored.triplets())
                .all(|(a, b)| a.to_bits() == b.to_bits()));
            assert_eq!(saved_definition(&restored), definition);
            // the drawing and the bounds are those of the reloaded stroke
            let reloaded = StrokeData::from_triplets(&raw.triplets());
            assert_eq!(reloaded.points.len(), reloaded_len, "{triplets:?}");
            assert!(reloaded.reloads_unchanged());
            assert_eq!(raw.runs(4), reloaded.runs(4));
            assert_eq!(raw.path(), reloaded.path());
            assert_eq!(raw.bounds(), reloaded.bounds());
            // the old form still reads as the file reader does
            let old = definition.replacen("$penStrokeRaw(", "$penStroke(", 1);
            crate::script::exec(&mut c, &format!("t = {old}")).unwrap();
            let read = c.stroke(c.id("t").unwrap()).unwrap();
            assert_eq!(codes(read), codes(&reloaded));
            assert!(saved_definition(read).starts_with("$penStroke("));
            // inside the saved value of a typed definition too
            let line = format!("u = $saved({definition}, PenStroke((0, 0), (1, 1)))");
            crate::script::exec(&mut c, &line).unwrap();
            assert_eq!(codes(c.stroke(c.id("u").unwrap()).unwrap()), codes(&raw));
        }

        // a click is a dot: one run of one point, with the bounds of it
        let dot = StrokeData::from_raw_triplets(&click);
        assert_points(&dot, &[Some((1.5, -2.0, M)), Some((1.5, -2.0, L))]);
        assert_eq!(dot.runs(4), vec![vec![(1.5, -2.0)]]);
        assert_eq!(dot.bounds(), Some([1.5, 1.5, -2.0, -2.0]));
        assert_eq!(
            saved_coords(&dot),
            "1.5000E0,-2.0000E0,1,1.5000E0,-2.0000E0,0"
        );
        // two short gestures: the second move follows the first line
        let two = StrokeData::from_raw_triplets(&[click, line].concat());
        assert_points(
            &two,
            &[
                Some((1.5, -2.0, M)),
                Some((1.5, -2.0, L)),
                Some((-3.0, 2.0, M)),
                Some((-1.0, 2.25, L)),
            ],
        );
        assert_eq!(
            two.runs(4),
            vec![vec![(1.5, -2.0)], vec![(-3.0, 2.0), (-1.0, 2.25)]]
        );
        assert_eq!(two.bounds(), Some([-3.0, 1.5, -2.0, 2.25]));
    }

    /// The typed command and the strokes of a file keep their breaks and
    /// their journal form.
    #[test]
    fn typed_and_reloaded_strokes_keep_the_form_of_the_file_reader() {
        let mut c = Construction::new();
        for (label, line, len) in [
            ("dot", "dot = PenStroke((1, 1))", 3),
            ("line", "line = PenStroke((-3, 2), (-1, 2))", 3),
        ] {
            crate::script::exec(&mut c, line).unwrap();
            let stroke = c.stroke(c.id(label).unwrap()).unwrap();
            assert_eq!(stroke.points.len(), len, "{line}");
            assert!(!stroke.points[len - 1].is_defined(), "{line}");
            assert!(stroke.reloads_unchanged(), "{line}");
            assert!(
                saved_definition(stroke).starts_with("$penStroke("),
                "{line}"
            );
        }
        // two subpaths of a file: a break before the second move and at the end
        let two = StrokeData::from_triplets(&[0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 2.0, 2.0, 1.0]);
        assert_eq!(two.points.len(), 5);
        assert!(two.reloads_unchanged());
        assert!(saved_definition(&two).starts_with("$penStroke("));
        assert!(StrokeData::from_triplets(&[]).reloads_unchanged());
        assert!(StrokeData::from_raw_triplets(&[]).points.is_empty());
        assert_eq!(saved_definition(&StrokeData::default()), "PenStroke()");
        assert_eq!(
            saved_stroke_literal("$penStroke(1, 2, 1)"),
            Some(("1, 2, 1", false))
        );
        assert_eq!(saved_stroke_literal("$penStrokeRaw()"), Some(("", true)));
        assert_eq!(saved_stroke_literal("$penStrokes(1)"), None);
        assert_eq!(saved_stroke_literal("PenStroke()"), None);
        // the limits of the saved form hold for the raw one
        assert!(c.add_raw_saved_stroke("bad", &["1", "x", "0"]).is_err());
        let long = "0,".repeat(MAX_JOURNAL_COORDS_BYTES);
        assert!(c.add_raw_saved_stroke_coords("long", &long).is_err());
    }

    /// Checks the points against `(x, y, code)`, `None` for a break; the
    /// coordinates within 1e-9.
    #[track_caller]
    fn assert_points(data: &StrokeData, expected: &[Option<(f64, f64, Segment)>]) {
        assert_eq!(data.points.len(), expected.len(), "{:?}", data.points);
        for (index, (point, want)) in data.points.iter().zip(expected).enumerate() {
            match *want {
                None => assert!(!point.is_defined(), "point {index}: {point:?}"),
                Some((x, y, segment)) => assert!(
                    point.segment == segment
                        && (point.x - x).abs() <= 1e-9
                        && (point.y - y).abs() <= 1e-9,
                    "point {index}: {point:?}, expected {want:?}"
                ),
            }
        }
    }

    fn erased(data: &StrokeData, rect: [f64; 4]) -> StrokeData {
        data.erase_rect(rect)
            .expect("no error")
            .expect("something left")
    }

    /// Whether the eraser handed the stroke back with its own points.
    fn untouched(data: &StrokeData, rect: [f64; 4]) -> bool {
        Arc::ptr_eq(&erased(data, rect).points, &data.points)
    }

    /// Measured in the reference at 112919f: `PenStroke((-3,2),(-1,2))`
    /// erased by `[-2.2, 1.8, 0.4, 0.4]`, to the last bit.
    #[test]
    fn erasing_the_middle_of_a_segment_matches_the_reference_bits() {
        let data = StrokeData::from_triplets(&[-3.0, 2.0, 1.0, -1.0, 2.0, 0.0]);
        let left = erased(&data, [-2.2, 1.8, 0.4, 0.4]);
        assert_points(
            &left,
            &[
                Some((-3.0, 2.0, M)),
                Some((-2.2, 2.0, L)),
                None,
                Some((-1.8, 2.0, M)),
                Some((-1.0, 2.0, L)),
                None,
            ],
        );
        let bits = |i: usize| (left.points[i].x.to_bits(), left.points[i].y.to_bits());
        assert_eq!(bits(1), ((-2.2f64).to_bits(), 2f64.to_bits()));
        assert_eq!(
            bits(3),
            ((-1.799_999_999_999_999_8_f64).to_bits(), 2f64.to_bits())
        );
        // the original is not touched
        assert_eq!(data.points.len(), 3);

        // (-3,0),(3,0) erased around the origin splits at -0.2 and 0.2
        let axis = StrokeData::from_triplets(&[-3.0, 0.0, 1.0, 3.0, 0.0, 0.0]);
        assert_points(
            &erased(&axis, [-0.2, -0.2, 0.4, 0.4]),
            &[
                Some((-3.0, 0.0, M)),
                Some((-0.2, 0.0, L)),
                None,
                Some((0.2, 0.0, M)),
                Some((3.0, 0.0, L)),
                None,
            ],
        );
    }

    #[test]
    fn erasing_cuts_a_segment_that_starts_inside_at_its_crossing() {
        let rect = [-0.5, -0.5, 1.0, 1.0];
        let leaving = StrokeData::from_triplets(&[0.0, 0.0, 1.0, 2.0, 0.0, 0.0]);
        assert_points(
            &erased(&leaving, rect),
            &[Some((0.5, 0.0, M)), Some((2.0, 0.0, L)), None],
        );
        let entering = StrokeData::from_triplets(&[2.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        assert_points(
            &erased(&entering, rect),
            &[Some((2.0, 0.0, M)), Some((0.5, 0.0, L)), None],
        );
        // wholly inside: nothing is left
        let within = StrokeData::from_triplets(&[-0.25, 0.0, 1.0, 0.25, 0.25, 0.0]);
        assert_eq!(within.erase_rect(rect), Ok(None));
    }

    /// `Rectangle2D.contains`: the lower edges are inside, the upper are not.
    #[test]
    fn erasing_follows_the_half_open_edges_of_the_rectangle() {
        let rect = [0.0, 0.0, 1.0, 1.0];
        let dot = |x: f64, y: f64| StrokeData::from_triplets(&[x, y, 1.0, x, y, 0.0]);
        // measured: a dot outside stays move, line, break; inside it goes
        assert!(untouched(&dot(5.0, 5.0), rect));
        assert_eq!(dot(5.0, 5.0).points.len(), 3);
        assert_eq!(dot(0.5, 0.5).erase_rect(rect), Ok(None));
        assert_eq!(dot(0.0, 0.0).erase_rect(rect), Ok(None));
        assert_eq!(dot(0.0, 0.5).erase_rect(rect), Ok(None));
        assert!(untouched(&dot(1.0, 1.0), rect));
        assert!(untouched(&dot(1.0, 0.5), rect));
        assert!(untouched(&dot(0.5, 1.0), rect));

        // a segment that ends on the upper edge crosses it once and stays
        let touching = StrokeData::from_triplets(&[2.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
        assert!(untouched(&touching, rect));
        // one that ends on the lower edge is cut where it already ends: the
        // same stroke again, which must not look like progress
        let ending = StrokeData::from_triplets(&[-1.0, 0.5, 1.0, 0.0, 0.5, 0.0]);
        assert!(untouched(&ending, rect));
        // a segment along an edge is parallel to it and crosses no other
        let along = StrokeData::from_triplets(&[0.25, 1.0, 1.0, 0.75, 1.0, 0.0]);
        assert!(untouched(&along, rect));
    }

    #[test]
    fn erasing_keeps_degenerate_and_undefined_pieces_as_the_reference() {
        let rect = [0.0, 0.0, 1.0, 1.0];
        // a segment too short to cross anything (its cross product with an
        // edge is zero within 1e-8) is kept whole in both directions
        let short = StrokeData::from_triplets(&[-5e-10, 0.5, 1.0, 5e-10, 0.5, 0.0]);
        assert!(untouched(&short, rect));
        let back = StrokeData::from_triplets(&[5e-10, 0.5, 1.0, -5e-10, 0.5, 0.0]);
        assert!(untouched(&back, rect));
        // an undefined `y` is outside and crosses nothing; the NaN does not
        // make the stroke look changed
        let hollow = StrokeData::from_triplets(&[0.5, f64::NAN, 1.0, 0.75, f64::NAN, 0.0]);
        assert!(untouched(&hollow, [-1.0, -1.0, 5.0, 5.0]));
        // an undefined stroke has nothing to keep
        assert_eq!(StrokeData::default().erase_rect(rect), Ok(None));
        // the reference fails on a stroke that ends inside a cubic piece
        let unfinished = StrokeData::from_triplets(&[5.0, 5.0, 1.0, 6.0, 6.0, 4.0]);
        assert!(unfinished.erase_rect(rect).is_err());

        let line = StrokeData::from_triplets(&[-1.0, 0.5, 1.0, 2.0, 0.5, 0.0]);
        for bad in [
            [f64::NAN, 0.0, 1.0, 1.0],
            [0.0, f64::INFINITY, 1.0, 1.0],
            [0.0, 0.0, f64::INFINITY, 1.0],
            [0.0, 0.0, 1.0, f64::NAN],
            [0.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, -1.0],
            [f64::MAX, 0.0, f64::MAX, 1.0],
        ] {
            assert!(line.erase_rect(bad).is_err(), "{bad:?}");
        }
        // more points than any saved stroke has
        let long = StrokeData {
            points: Arc::new(vec![StrokePoint::new(5.0, 5.0, L); MAX_ERASE_POINTS + 1]),
            defined: true,
        };
        assert!(long.erase_rect(rect).is_err());
    }

    #[test]
    fn erasing_keeps_the_order_of_subpaths_and_of_repeated_crossings() {
        let rect = [-0.5, -0.5, 1.0, 1.0];
        // two subpaths through the rectangle, each split in two
        let cross = StrokeData::from_triplets(&[
            -3.0, 0.0, 1.0, 3.0, 0.0, 0.0, 0.0, -3.0, 1.0, 0.0, 3.0, 0.0,
        ]);
        assert_eq!(cross.points.len(), 6);
        assert_points(
            &erased(&cross, rect),
            &[
                Some((-3.0, 0.0, M)),
                Some((-0.5, 0.0, L)),
                None,
                Some((0.5, 0.0, M)),
                Some((3.0, 0.0, L)),
                None,
                Some((0.0, -3.0, M)),
                Some((0.0, -0.5, L)),
                None,
                Some((0.0, 0.5, M)),
                Some((0.0, 3.0, L)),
                None,
            ],
        );
        // one subpath that passes twice: the crossings of each piece are
        // ordered from its own start
        let twice = StrokeData::from_triplets(&[-2.0, 0.0, 1.0, 2.0, 0.0, 0.0, -2.0, 0.0, 0.0]);
        let once = erased(&twice, rect);
        assert_points(
            &once,
            &[
                Some((-2.0, 0.0, M)),
                Some((-0.5, 0.0, L)),
                None,
                Some((0.5, 0.0, M)),
                Some((2.0, 0.0, L)),
                Some((0.5, 0.0, L)),
                None,
                Some((-0.5, 0.0, M)),
                Some((-2.0, 0.0, L)),
                None,
            ],
        );
        // what is left ends on the edges: erasing again makes no progress
        assert!(untouched(&once, rect));
        // a subpath away from the rectangle is kept between erased ones
        let mixed = StrokeData::from_triplets(&[
            0.0, 0.0, 1.0, 0.25, 0.25, 0.0, 5.0, 5.0, 1.0, 6.0, 5.0, 0.0, -0.25, 0.0, 1.0, 0.0,
            0.25, 0.0,
        ]);
        assert_points(
            &erased(&mixed, rect),
            &[Some((5.0, 5.0, M)), Some((6.0, 5.0, L)), None],
        );
    }

    #[test]
    fn erasing_crosses_the_cubic_itself_and_not_its_chord() {
        // an arch over the origin: x = 6t - 3, y = 12 t (1 - t)
        let arch = StrokeData::from_triplets(&[
            -3.0, 0.0, 1.0, -1.0, 4.0, 4.0, 1.0, 4.0, 4.0, 3.0, 0.0, 3.0,
        ]);
        assert_eq!(arch.points.len(), 5);
        // the chord passes through this rectangle, the curve does not: the
        // piece keeps its control points
        assert!(untouched(&arch, [-0.5, -0.5, 1.0, 1.0]));
        // around the top, the piece is cut at x = -0.5 and 0.5 on the
        // curve, where y = 35/12; as in the reference the two rests are
        // lines to the crossings
        let top = 35.0 / 12.0;
        assert_points(
            &erased(&arch, [-0.5, 2.5, 1.0, 1.0]),
            &[
                Some((-3.0, 0.0, M)),
                Some((-0.5, top, L)),
                None,
                Some((0.5, top, M)),
                Some((3.0, 0.0, L)),
                None,
            ],
        );
        // an end inside: one crossing on the lower `x` edge, at t = 11/12
        let end = erased(&arch, [2.5, -0.5, 1.0, 2.0]);
        assert_points(
            &end,
            &[
                Some((-3.0, 0.0, M)),
                Some((2.5, 12.0 * (11.0 / 12.0) * (1.0 / 12.0), L)),
                None,
            ],
        );
        // a straight cubic piece crosses like the line it draws
        let flat = StrokeData::from_triplets(&[
            -3.0, 0.0, 1.0, -1.0, 0.0, 4.0, 1.0, 0.0, 4.0, 3.0, 0.0, 3.0,
        ]);
        assert_points(
            &erased(&flat, [-0.5, -0.5, 1.0, 1.0]),
            &[
                Some((-3.0, 0.0, M)),
                Some((-0.5, 0.0, L)),
                None,
                Some((0.5, 0.0, M)),
                Some((3.0, 0.0, L)),
                None,
            ],
        );
    }

    /// Recorded from the reference at 112919f: the copy of a stroke that is
    /// typed in its command.
    #[test]
    fn a_copy_takes_a_stroke_that_its_command_holds() {
        let script = "q = AttachCopyToView(PenStroke((-3, 2), (-1, 2)), 1)";
        let c = crate::script::load(script).unwrap();
        let copy = c.stroke(c.id("q").unwrap()).unwrap().runs(1);
        assert_eq!((copy.len(), copy[0].len()), (1, 2));
        for (point, x) in copy[0].iter().zip([-3.0, -1.0]) {
            assert!((point.0 - x).abs() <= 1e-9 && (point.1 - 2.0).abs() <= 1e-9);
        }
    }

    /// Recorded from the reference at 112919f: the eraser cuts the copy of a
    /// stroke, which is whole again once it is computed.
    #[test]
    fn a_copy_of_a_stroke_is_cut_until_it_is_computed_again() {
        let script = "p = PenStroke((-3, 2), (-1, 2))\nq = AttachCopyToView(p, 1)";
        let mut c = crate::script::load(script).unwrap();
        let [p, q] = ["p", "q"].map(|label| c.id(label).unwrap());
        let whole = c.stroke(q).unwrap().clone();
        let cut = whole.erase_rect([-2.14, 1.8, 0.4, 0.4]).unwrap().unwrap();
        assert!(!c.cut_stroke_copy(p, cut.clone()), "no copy");
        let points = c.attached_stroke_points;
        assert!(c.cut_stroke_copy(q, cut.clone()));
        assert_eq!(c.attached_stroke_points, points + 3);
        assert_eq!(c.stroke(q).unwrap().runs(1).len(), 2);
        assert_eq!(c.cut_stroke_copies().collect::<Vec<_>>(), [q]);

        // another construction of the same journal takes the cut over
        let mut again = crate::script::load(script).unwrap();
        again.carry_cut_strokes_from(&c);
        assert_eq!(again.stroke(q).unwrap().runs(1), cut.runs(1));

        assert!(!c.update_stroke_copy(p), "no copy");
        assert!(c.update_stroke_copy(q));
        assert_eq!(c.stroke(q).unwrap().runs(1), whole.runs(1));
        assert_eq!(c.cut_stroke_copies().count(), 0);
        assert_eq!(c.attached_stroke_points, points);

        // a change of the source computes the copy too
        let source = c.stroke(p).unwrap().clone();
        assert!(again.set_pen_stroke(p, source));
        assert_eq!(again.stroke(q).unwrap().runs(1), whole.runs(1));
        assert_eq!(again.cut_stroke_copies().count(), 0);
    }
}
