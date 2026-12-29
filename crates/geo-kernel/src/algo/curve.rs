// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDistancePointObject.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Derivative.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/cas/LengthFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/cas/AlgoLengthCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoCurveCartesianND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/cas/AlgoIntegralDefinite.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use crate::expr::derivative::FunctionDerivative;
use crate::expr::IntersectionWork;
use crate::tol::STANDARD_PRECISION;
use crate::{Construction, Id, Kind, Value};

#[path = "curve_matrix.rs"]
pub(crate) mod matrix;

use super::transform::{Map, TransformDef};
use super::vector::matrix::Matrix;
use crate::algo::transform::{dilation_preimage, zero_dilation};
use crate::expr::list::{Image, ImageTransform};
use matrix::Plan;

/// Bounds of the reference function-to-curve conversion. Only legacy saved
/// interval functions carry a domain in addition to their expression.
pub(crate) fn function_graph_range(c: &Construction, id: Id) -> Option<Value> {
    let interval = crate::expr::function_interval(c, id);
    if interval.is_none() && c.value(id) != Value::Function {
        return None;
    }
    let [start, end] = interval.flatten().unwrap_or_else(|| {
        let [xmin, xmax, ymin, ymax, ..] = c
            .live_geometry_view()
            .unwrap_or(crate::kernel::locus::HEADLESS_VIEW);
        if xmin == xmax {
            [-10.0, 10.0]
        } else {
            [
                (2.0 * xmin) - xmax + ymin - ymax,
                (2.0 * xmax) - xmin + ymax - ymin,
            ]
        }
    });
    (start <= end).then_some(Value::Curve { start, end })
}

/// A bracket with a nonpositive left value and a nonnegative right value.
pub(crate) fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..60 {
        let mid = lo.midpoint(hi);
        if mid == lo || mid == hi {
            break;
        }
        if f(mid) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    lo.midpoint(hi)
}

/// Differentiate through the public function evaluator. The symmetric
/// five-point rule cancels the quadratic error of a centered difference.
pub(crate) fn slope(f: impl Fn(f64) -> f64, x: f64) -> f64 {
    let h = 0.0005 * x.abs().max(1.0);
    let coarse = f(x + 2.0 * h) - f(x - 2.0 * h);
    let fine = f(x + h) - f(x - h);
    (8.0 * fine - coarse) / (12.0 * h)
}

/// `LengthFunction.integral`: the arc length of the graph of `id` between
/// `a` and `b`. `T = hypot(1, f'(x))` is integrated by GeoGebra's adaptive
/// Gauss quadrature; an end where `T` is infinite but the function has a
/// value is replaced by a short chord.
pub(crate) fn length(c: &Construction, id: Id, a: f64, b: f64) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let function = FunctionDerivative::new(c, id)?;
    let f = |x| function.value(x);
    let t = |x| 1.0f64.hypot(function.slope(x));
    let mut min = a;
    let mut max = b;
    let mut edges = 0.0;
    let dx = (b - a) * crate::tol::MAX_PRECISION;
    if t(min).is_infinite() {
        edges += dx.hypot(f(min + dx) - f(min));
        min += dx;
    }
    if t(max).is_infinite() {
        edges += dx.hypot(f(max - dx) - f(max));
        max -= dx;
    }
    Some(super::elliptic::numeric_integration(&t, min, max).abs() + edges)
}

/// Search for stationary points of squared distance in the interval that
/// can improve on the point at the source's x coordinate.
pub(crate) fn closest(c: &Construction, id: Id, point: (f64, f64)) -> Option<(f64, f64)> {
    closest_graph(c, id, point, false)
}

pub(crate) fn closest_graph(
    c: &Construction,
    id: Id,
    (px, py): (f64, f64),
    anchor: bool,
) -> Option<(f64, f64)> {
    let f = |x| c.function_value(id, x).unwrap_or(f64::NAN);
    let squared = |x: f64| (x - px).powi(2) + (f(x) - py).powi(2);
    // AlgoDistancePointObject first solves the polynomial equation for
    // stationary distance. Use the same solver as a point on the graph.
    let work = IntersectionWork::new();
    if let Some(fraction) = work.fraction(c, id).filter(|(_, q)| q.len() == 1) {
        let x = super::path::closest_polynomial_x(&work, fraction, px, py)?;
        let y = f(x);
        return (x.is_finite() && y.is_finite()).then_some((x, y));
    }
    let mut best = px;
    let mut best_y = f(px);
    let mut distance = (best_y - py).powi(2);
    if !distance.is_finite() {
        let boundary = |sign: f64| {
            let mut offset = sign * 0.1;
            while offset.abs() < 1e15 {
                let mut to = px + offset;
                if !f(to).is_nan() {
                    let mut from = px + offset / 2.0;
                    for _ in 0..15 {
                        let mid = from.midpoint(to);
                        if squared(mid).is_nan() || squared(to) < squared(mid) {
                            from = mid;
                        } else {
                            to = mid;
                        }
                    }
                    return to;
                }
                offset *= 2.0;
            }
            f64::NAN
        };
        let (left, right) = (boundary(-1.0), boundary(1.0));
        best = if squared(left) < squared(right) {
            left
        } else {
            right
        };
        best_y = f(best);
    } else if distance > 0.0 && !crate::expr::is_sampled_function(c, id) {
        // The fast derivative of a sampled function is undefined, so the
        // reference has no stationary roots to replace the point at px.
        let radius = distance.sqrt();
        let steps = (20.0 * radius).clamp(200.0, 10_000.0) as usize;
        let left = px - radius;
        let right = px + radius;
        let start = crate::expr::work_done();
        let exhausted = || {
            work.exhausted() || crate::expr::work_done() - start > crate::expr::MAX_EVALUATION_WORK
        };
        // AlgoDistancePointObject builds the derivative of squared distance
        // and passes its roots through AlgoRoots' residual and hole checks.
        let samples = work.restricted_samples(c, id);
        let direct = if anchor { work.elementary(c, id) } else { None };
        let analytic = std::cell::LazyCell::new(|| FunctionDerivative::new(c, id));
        // The bracket solver resamples the two grid endpoints and checks
        // the residual at the returned root. Keep the last four elementary
        // samples within this solve. Signed zero matters at a pole.
        let recent = std::cell::Cell::new([(f64::NAN.to_bits(), (f64::NAN, f64::NAN)); 4]);
        let derivative = |x: f64| {
            if let Some(graph) = &direct {
                let mut values = recent.get();
                let (y, dy) =
                    if let Some((_, pair)) = values.iter().find(|(t, _)| *t == x.to_bits()) {
                        if !work.charge(1) {
                            return f64::NAN;
                        }
                        *pair
                    } else {
                        let pair = graph.sample::<true>(&work, x);
                        values.rotate_right(1);
                        values[0] = (x.to_bits(), pair);
                        recent.set(values);
                        pair
                    };
                if y.is_nan() || dy.is_finite() {
                    return 2.0 * (x - px) + 2.0 * ((y - py) * dy);
                }
            }
            if let Some(sample) = &samples {
                let (y, dy) = sample(x);
                return 2.0 * (x - px) + 2.0 * ((y - py) * dy);
            }
            let dy = analytic
                .as_ref()
                .map(|function| function.slope(x))
                .filter(|slope| slope.is_finite())
                .unwrap_or_else(|| slope(f, x));
            2.0 * (x - px) + 2.0 * ((f(x) - py) * dy)
        };
        for root in super::intersect::function_roots::fixed_steps_roots(
            &derivative,
            left,
            right,
            steps,
            exhausted,
        ) {
            // The horizontal component alone can rule out a better foot.
            // Retain the winning ordinate instead of sampling it twice.
            let dx2 = (root - px).powi(2);
            if distance <= dx2 + STANDARD_PRECISION {
                continue;
            }
            let y = f(root);
            let value = dx2 + (y - py).powi(2);
            if distance > value + STANDARD_PRECISION {
                best = root;
                best_y = y;
                distance = value;
            }
        }
        if exhausted() {
            return None;
        }
    }
    (best.is_finite() && best_y.is_finite()).then_some((best, best_y))
}

/// A Cartesian curve evaluated with a shared work limit across coordinates.
pub(super) struct Cartesian<'a> {
    source: CurveSource<'a>,
    start: f64,
    end: f64,
    work_at_start: u64,
}

// an image keeps its fixed-size expression plan on the stack; boxing it
// would allocate on every sample
#[allow(clippy::large_enum_variant)]
enum CurveSource<'a> {
    Coordinates([Id; 2], Box<[FunctionDerivative<'a>; 2]>),
    Spline(std::sync::Arc<super::analysis::Spline>),
    /// A curve derivative: both coordinates sample the calculus record's
    /// two trees (`Derivative(curve)`).
    Calculus(&'a Construction, Id),
    ParametricDerivative(Box<Cartesian<'a>>),
    Dilated {
        original: Box<Cartesian<'a>>,
        ratio: f64,
        center: (f64, f64),
    },
    /// The graph of a function, read as the curve `(t, f(t))`.
    Graph {
        construction: &'a Construction,
        function: Id,
        derivative: Option<Box<FunctionDerivative<'a>>>,
    },
    /// An image under a matrix. The plan holds the expressions
    /// `GeoCurveCartesian.matrixTransform` builds for the coordinates, and
    /// `zero` which of them is a leaf constant of zero.
    Matrix {
        source: Box<Cartesian<'a>>,
        matrix: Matrix,
        plan: Plan,
        zero: [Option<f64>; 2],
    },
    /// The image under a map of the plane: `Translate`, `Rotate`, `Mirror`
    /// in a point or a line, `Shear` and `Stretch` build the coordinate
    /// expressions of the source into those of the image.
    Moved(Box<Cartesian<'a>>, Map),
    /// The image under the inversion in a circle of radius `r` around
    /// `center` (`GeoCurveCartesianND.mirror`): each coordinate is scaled
    /// by `r² / |p - center|²`.
    Inverted {
        original: Box<Cartesian<'a>>,
        center: (f64, f64),
        r2: f64,
    },
    /// The graph of the image of a function under the transformations that
    /// keep it a function: `(t, map(f))`, the map composed from them.
    GraphImage {
        construction: &'a Construction,
        function: Id,
        map: FunctionMap,
    },
    /// The boundary of a polygon (`closed`) or of a polyline as the curve
    /// the reference makes of it (`setFromPolyLine`): straight from one
    /// point to the next, the parameter counting the segments.
    Boundary {
        construction: &'a Construction,
        id: Id,
        closed: bool,
    },
}

enum LinePolynomial<'a> {
    Coefficients(Vec<f64>),
    Spline(&'a super::analysis::Spline, (f64, f64, f64)),
}

fn line_coefficients(
    x: &[f64],
    y: &[f64],
    (a, b, constant): (f64, f64, f64),
    work: &IntersectionWork,
) -> Option<Vec<f64>> {
    let len = x.len().max(y.len());
    if !work.charge(len as u64) {
        return None;
    }
    let mut coefficients = vec![0.0; len];
    for (coefficient, v) in coefficients.iter_mut().zip(x) {
        *coefficient = a * v;
    }
    for (coefficient, v) in coefficients.iter_mut().zip(y) {
        *coefficient += b * v;
    }
    coefficients[0] += constant;
    Some(coefficients)
}

/// `Function.translateY`, which adds nothing for a shift of zero: an image
/// from a center on the axis keeps the signed zero of the product.
fn dilated(value: f64, ratio: f64, center: f64) -> f64 {
    if center == 0.0 {
        ratio * value
    } else {
        ratio * (value - center) + center
    }
}

/// `GeoCurveCartesianND.applyCircleInversion`: the point of the translated
/// curve times `r² / |p|²`, translated back.
fn inverted((x, y): (f64, f64), (cx, cy): (f64, f64), r2: f64) -> (f64, f64) {
    let (dx, dy) = (x + (-cx), y + (-cy));
    let scale = r2 / ((0.0 + dx * dx) + dy * dy);
    (dx * scale + cx, dy * scale + cy)
}

/// The point of the boundary of the polygon or the polyline `id` at `t`
/// (`setFromPolyLine`): the segments that are not a point are counted from
/// 0, and `t` runs along them; the vertex of an undefined point is not a
/// number.
fn boundary_point(c: &Construction, id: Id, closed: bool, t: f64) -> (f64, f64) {
    match boundary_segment(c, id, closed, t) {
        Some((index, p, q)) => (
            p.0 + (t - index) * (q.0 - p.0),
            p.1 + (t - index) * (q.1 - p.1),
        ),
        None => (f64::NAN, f64::NAN),
    }
}

fn boundary_direction(c: &Construction, id: Id, closed: bool, t: f64) -> (f64, f64) {
    match boundary_segment(c, id, closed, t) {
        Some((_, p, q)) => (q.0 - p.0, q.1 - p.1),
        None => (f64::NAN, f64::NAN),
    }
}

/// A segment of a boundary: its index from 0 and its end points.
type BoundarySegment = (f64, (f64, f64), (f64, f64));

/// The segment of the boundary at `t`.
fn boundary_segment(c: &Construction, id: Id, closed: bool, t: f64) -> Option<BoundarySegment> {
    if !t.is_finite() {
        return None;
    }
    let count = super::polygon::boundary_segments_of(c, id, closed)?;
    // at or past the last point the curve ends there
    let index = t.floor().clamp(0.0, count.saturating_sub(1) as f64);
    let mut previous: Option<(f64, f64)> = None;
    let mut k = 0.0f64;
    for vertex in c
        .vertices(id)
        .chain(c.vertices(id).next().filter(|_| closed))
    {
        let point = vertex.unwrap_or((f64::NAN, f64::NAN));
        let Some(p) = previous else {
            previous = Some(point);
            continue;
        };
        previous = Some(point);
        if p == point {
            continue;
        }
        if k == index {
            return Some((k, p, point));
        }
        k += 1.0;
    }
    None
}

/// `GeoCurveCartesian.evaluateCurve`: the point of the curve at `t`, with no
/// regard to its interval.
pub(crate) fn evaluate(c: &Construction, id: Id, t: f64) -> Option<(f64, f64)> {
    let curve = Cartesian::new(c, id).or_else(|| Cartesian::retained_spline(c, id))?;
    Some(curve.value(t))
}

/// The longest chain of curve objects a curve is read through.
const MAX_CURVE_DEPTH: u8 = 12;

impl<'a> Cartesian<'a> {
    pub(super) fn new(c: &'a Construction, id: Id) -> Option<Self> {
        Self::with_depth(c, id, MAX_CURVE_DEPTH)
    }

    /// The copy a curve object made of a list element, as it was when the
    /// object was last defined: `AlgoListElement` only flags its element
    /// when it no longer fits, and `AlgoLengthCurve` goes on measuring the
    /// expressions of that copy.
    pub(super) fn stale_element(c: &'a Construction, id: Id) -> Option<Self> {
        if !matches!(c.def(id), crate::Def::Expr(_)) {
            return None;
        }
        let slot = crate::expr::stale_element_slot(c, id)?;
        let Value::Curve { start, end } = slot.value else {
            return None;
        };
        match slot.image() {
            Some(image) => Self::image(c, image, start, end, MAX_CURVE_DEPTH),
            None => slot
                .object_id()
                .and_then(|source| Self::with_depth(c, source, MAX_CURVE_DEPTH)),
        }
    }

    /// The functions of a spline that is undefined now: `AlgoSpline` only
    /// flags its curve and leaves the functions of the last solve in it.
    /// What evaluates, measures or intersects the curve does not ask for
    /// the flag.
    pub(super) fn retained_spline(c: &Construction, id: Id) -> Option<Self> {
        let crate::Def::Analysis(super::analysis::AnalysisDef::Spline(input)) = c.def(id) else {
            return None;
        };
        Some(Self {
            source: CurveSource::Spline(c.analysis.retained_spline(id, input)?),
            start: 0.0,
            end: 1.0,
            work_at_start: crate::expr::work_done(),
        })
    }

    fn with_depth(c: &'a Construction, id: Id, depth: u8) -> Option<Self> {
        use super::{analysis::AnalysisDef, measure::MeasureDef, vector::VectorDef};
        use crate::{Def, Kind};
        let id = c.conditional_source(id)?;
        let Value::Curve { start, end } = c.value(id) else {
            return None;
        };
        let source = match c.def(id) {
            Def::Measure(MeasureDef::CartesianCurve {
                coordinates: [x, y],
                ..
            }) => {
                let ids = [Id(x as usize), Id(y as usize)];
                CurveSource::Coordinates(
                    ids,
                    Box::new([
                        FunctionDerivative::new(c, ids[0])?,
                        FunctionDerivative::new(c, ids[1])?,
                    ]),
                )
            }
            Def::Analysis(AnalysisDef::Spline(input)) => {
                // the object's own functions: the last solve it kept when
                // its `compute` threw
                CurveSource::Spline(c.analysis.spline_of(c, id, input)?)
            }
            Def::Calculus(super::calculus::CalculusDef::CurveDerivative { .. }) => {
                CurveSource::Calculus(c, id)
            }
            Def::Analysis(AnalysisDef::ParametricDerivative(id)) => {
                CurveSource::ParametricDerivative(Box::new(Self::with_depth(
                    c,
                    id,
                    depth.checked_sub(1)?,
                )?))
            }
            Def::Transform(TransformDef::Dilate {
                src,
                factor,
                center,
                ..
            }) => {
                return Some(Self::dilated(
                    Self::with_depth(c, src, depth.checked_sub(1)?)?,
                    c.number(factor).unwrap_or(f64::NAN),
                    center.map_or((0.0, 0.0), |id| c.point(id).unwrap_or((f64::NAN, f64::NAN))),
                    start,
                    end,
                ));
            }
            Def::Vector(VectorDef::ApplyMatrix {
                matrix,
                src,
                kind: Kind::Curve,
            }) => {
                let source = Self::with_depth(c, src, depth.checked_sub(1)?)?;
                let matrix = Matrix::read_numbers(c.elements(matrix)?)?;
                return Some(Self::matrix(source, matrix, start, end));
            }
            Def::Vector(VectorDef::ApplyMatrix {
                matrix,
                src,
                kind: Kind::Function,
            }) => {
                let source = Self::graph(c, src);
                let matrix = Matrix::read_numbers(c.elements(matrix)?)?;
                return Some(Self::matrix(source, matrix, start, end));
            }
            // `Element(list, n)`: the copy of the list's curve (`AlgoListElement`),
            // the image it holds or the named curve it refers to
            Def::Expr(_) => {
                return match crate::expr::element_slot(c, id) {
                    Some(slot) => match slot.image() {
                        Some(image) => Self::image(c, image, start, end, depth.checked_sub(1)?),
                        None => slot
                            .object_id()
                            .and_then(|source| Self::with_depth(c, source, depth.checked_sub(1)?)),
                    },
                    None => None,
                };
            }
            _ => return None,
        };
        Some(Self {
            source,
            start,
            end,
            work_at_start: crate::expr::work_done(),
        })
    }

    /// The graph of a function as a curve source.
    fn graph(c: &'a Construction, function: Id) -> Self {
        let derivative = FunctionDerivative::for_curve_graph(c, function).map(Box::new);
        Self::from_source(CurveSource::Graph {
            construction: c,
            function,
            derivative,
        })
    }

    /// The image of a curve or of a function graph under the transformations
    /// of the lists it is an element of (`GeoCurveCartesian.dilate` and
    /// `matrixTransform` on the output of `set`), the innermost first,
    /// with the parameter range of the image. `depth` bounds the chain of
    /// objects the image reads its source through.
    fn image(c: &'a Construction, image: &Image, start: f64, end: f64, depth: u8) -> Option<Self> {
        // the transformations that keep a function a function are read as
        // the function's own; the graph of their image is the curve the
        // others start from
        let leading = if image.kind == Kind::Function {
            image
                .transforms()
                .take_while(|transform| keeps_function(transform))
                .count()
        } else {
            0
        };
        let mut cartesian = match image.kind {
            Kind::Curve => Self::with_depth(c, image.source, depth)?,
            Kind::Function if leading == 0 => Self::graph(c, image.source),
            Kind::Function => Self::from_source(CurveSource::GraphImage {
                construction: c,
                function: image.source,
                map: composed(c, image, leading)?,
            }),
            Kind::Polygon | Kind::PolyLine => Self::from_source(CurveSource::Boundary {
                construction: c,
                id: image.source,
                closed: image.kind == Kind::Polygon,
            }),
            _ => return None,
        };
        for transform in image.transforms().skip(leading) {
            cartesian = match *transform {
                ImageTransform::Matrix(matrix) => Self::matrix(cartesian, matrix, start, end),
                ImageTransform::Dilate { ratio, center } => {
                    Self::dilated(cartesian, ratio, center, start, end)
                }
                ImageTransform::Affine(map) => Self::moved(cartesian, map, start, end),
                ImageTransform::Invert { center, radius } => {
                    Self::inverted(cartesian, center, radius, start, end)
                }
            };
        }
        Some(cartesian)
    }

    pub(super) fn list_image(
        c: &'a Construction,
        list: crate::expr::List<'a>,
        index: usize,
        (start, end): (f64, f64),
    ) -> Option<Self> {
        Self::image(c, list.curve_image_at(index)?, start, end, MAX_CURVE_DEPTH)
    }

    /// A map of the plane: the coordinates of the image are those of the
    /// source, mapped.
    fn moved(source: Self, map: Map, start: f64, end: f64) -> Self {
        Self {
            source: CurveSource::Moved(Box::new(source), map),
            start,
            end,
            work_at_start: crate::expr::work_done(),
        }
    }

    /// The inversion in the circle of `radius` around `center`.
    fn inverted(source: Self, center: (f64, f64), radius: f64, start: f64, end: f64) -> Self {
        Self {
            source: CurveSource::Inverted {
                original: Box::new(source),
                center,
                r2: radius * radius,
            },
            start,
            end,
            work_at_start: crate::expr::work_done(),
        }
    }

    /// `Dilate`: the source maps its coordinates and keeps its parameter
    /// range (`GeoCurveCartesian.dilate`).
    fn dilated(source: Self, ratio: f64, center: (f64, f64), start: f64, end: f64) -> Self {
        Self {
            source: CurveSource::Dilated {
                original: Box::new(source),
                ratio,
                center,
            },
            start,
            end,
            work_at_start: crate::expr::work_done(),
        }
    }

    /// The image of `source` under a 2 by 2 or a 3 by 3 matrix, built like
    /// `GeoCurveCartesian.matrixTransform` from the coordinates as they are
    /// now, with the parameter range of the image.
    fn matrix(source: Self, matrix: Matrix, start: f64, end: f64) -> Self {
        let zero = source.zero();
        let plan = Plan::new(matrix, zero);
        let zero = plan.leaf_zero(zero);
        Self {
            source: CurveSource::Matrix {
                source: Box::new(source),
                matrix,
                plan,
                zero,
            },
            start,
            end,
            work_at_start: crate::expr::work_done(),
        }
    }

    fn from_source(source: CurveSource<'a>) -> Self {
        Self {
            source,
            start: 0.0,
            end: 0.0,
            work_at_start: crate::expr::work_done(),
        }
    }

    /// Whether each coordinate's expression is a leaf `MyDouble` of zero,
    /// with its sign. Only an image holds one, or a graph whose expression
    /// is a literal zero.
    fn zero(&self) -> [Option<f64>; 2] {
        match &self.source {
            CurveSource::Graph { derivative, .. } => {
                [None, derivative.as_ref().and_then(|d| d.literal_zero())]
            }
            CurveSource::Matrix { zero, .. } => *zero,
            _ => [None; 2],
        }
    }

    /// Whether each coordinate reads the parameter (`containsDeep`).
    fn reads(&self) -> [bool; 2] {
        match &self.source {
            CurveSource::Coordinates(_, f) => [f[0].reads_variable(), f[1].reads_variable()],
            CurveSource::Graph { derivative, .. } => {
                [true, derivative.as_ref().is_none_or(|d| d.reads_variable())]
            }
            CurveSource::Dilated { original, .. } => original.reads(),
            CurveSource::Matrix { source, plan, .. } => plan.reads(source.reads()),
            CurveSource::Moved(original, map) => {
                let [[m00, m01], [m10, m11]] = map.affine().0;
                let [rx, ry] = original.reads();
                [
                    m00 != 0.0 && rx || m01 != 0.0 && ry,
                    m10 != 0.0 && rx || m11 != 0.0 && ry,
                ]
            }
            _ => [true; 2],
        }
    }

    /// Whether the derivative tree of each coordinate is a leaf `MyDouble`
    /// of zero, with its sign.
    fn first_zero(&self) -> [Option<f64>; 2] {
        match &self.source {
            CurveSource::Coordinates(_, f) => {
                [f[0].derivative_leaf_zero(), f[1].derivative_leaf_zero()]
            }
            CurveSource::Graph { derivative, .. } => {
                // `t` differentiates to the leaf 1
                [
                    None,
                    derivative.as_ref().and_then(|d| d.derivative_leaf_zero()),
                ]
            }
            // `MULTIPLY(ratio, expression)` keeps a zero leaf of the expression
            CurveSource::Dilated { original, .. } => original.first_zero(),
            CurveSource::Matrix { source, plan, .. } => plan.first_zero(source),
            _ => [None; 2],
        }
    }

    pub(super) fn polynomial_line_roots(
        &self,
        c: &Construction,
        work: &IntersectionWork,
        line: (f64, f64, f64),
    ) -> Option<Vec<f64>> {
        use super::intersect::graph_roots;
        match self.line_polynomial(c, work, line)? {
            LinePolynomial::Coefficients(coefficients) => {
                let roots = graph_roots(&coefficients, &|units| work.charge(units));
                (!roots.is_empty()).then_some(roots)
            }
            LinePolynomial::Spline(spline, (a, b, constant)) => {
                let mut roots = Vec::new();
                for (left, right, row) in spline.pieces() {
                    let mut coefficients: Vec<f64> =
                        row.iter().rev().map(|&[x, y]| a * x + b * y).collect();
                    coefficients[0] += constant;
                    for parameter in graph_roots(&coefficients, &|units| work.charge(units)) {
                        // Adjacent pieces meet at a knot. Rounding can put either
                        // polynomial's root just outside its own interval.
                        if (left - STANDARD_PRECISION..=right + STANDARD_PRECISION)
                            .contains(&parameter)
                        {
                            roots.push(parameter.clamp(left, right));
                        }
                    }
                    if work.exhausted() {
                        return Some(Vec::new());
                    }
                }
                Some(roots)
            }
        }
    }

    pub(super) fn polynomial_coordinates(
        &self,
        c: &Construction,
        work: &IntersectionWork,
    ) -> Option<[Vec<f64>; 2]> {
        let coordinate = |line| match self.line_polynomial(c, work, line)? {
            LinePolynomial::Coefficients(values) => Some(values),
            LinePolynomial::Spline(..) => None,
        };
        Some([coordinate((1.0, 0.0, 0.0))?, coordinate((0.0, 1.0, 0.0))?])
    }

    fn line_polynomial(
        &self,
        c: &Construction,
        work: &IntersectionWork,
        (a, b, constant): (f64, f64, f64),
    ) -> Option<LinePolynomial<'_>> {
        let coefficients = match &self.source {
            CurveSource::Coordinates([x, y], _) => {
                let x = work.curve_polynomial(c, *x)?;
                let y = work.curve_polynomial(c, *y)?;
                line_coefficients(&x, &y, (a, b, constant), work)?
            }
            // a derivative curve keeps its own trees; a line intersection
            // falls back to the numeric path
            CurveSource::Calculus(..) => return None,
            CurveSource::Spline(spline) => {
                return Some(LinePolynomial::Spline(spline, (a, b, constant)));
            }
            CurveSource::Dilated {
                original,
                ratio,
                center: (x, y),
            } => {
                return original.line_polynomial(
                    c,
                    work,
                    (
                        a * ratio,
                        b * ratio,
                        constant + (1.0 - ratio) * (a * x + b * y),
                    ),
                );
            }
            CurveSource::Matrix { source, matrix, .. } => {
                let line = matrix.pull_back_affine_line((a, b, constant))?;
                return source.line_polynomial(c, work, line);
            }
            CurveSource::Moved(source, map) => {
                // the line in the image, read as a line of the source
                let ([[m00, m01], [m10, m11]], (tx, ty)) = map.affine();
                let determinant = m00 * m11 - m01 * m10;
                if determinant == 0.0 || !determinant.is_finite() {
                    return None;
                }
                return source.line_polynomial(
                    c,
                    work,
                    (
                        a * m00 + b * m10,
                        a * m01 + b * m11,
                        constant + a * tx + b * ty,
                    ),
                );
            }
            // an inversion, a boundary and the image of a function graph are not polynomial
            CurveSource::Inverted { .. }
            | CurveSource::Boundary { .. }
            | CurveSource::GraphImage { .. } => return None,
            CurveSource::Graph { function, .. } => {
                let y = work.curve_polynomial(c, *function)?;
                line_coefficients(&[0.0, 1.0], &y, (a, b, constant), work)?
            }
            CurveSource::ParametricDerivative(original) => {
                let LinePolynomial::Coefficients(x) =
                    original.line_polynomial(c, work, (1.0, 0.0, 0.0))?
                else {
                    return None;
                };
                let dx = *x.get(1)?;
                if dx == 0.0 || x.iter().skip(2).any(|&coefficient| coefficient != 0.0) {
                    return None;
                }
                let LinePolynomial::Coefficients(y) =
                    original.line_polynomial(c, work, (0.0, 1.0, 0.0))?
                else {
                    return None;
                };
                let dy: Vec<_> = y
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(power, coefficient)| power as f64 * coefficient)
                    .collect();
                // With a nonzero constant x', y'/x' is also polynomial.
                line_coefficients(&x, &dy, (a, b / dx, constant), work)?
            }
        };
        Some(LinePolynomial::Coefficients(coefficients))
    }

    pub(super) fn value(&self, t: f64) -> (f64, f64) {
        if !self.has_budget() {
            return (f64::NAN, f64::NAN);
        }
        match &self.source {
            CurveSource::Coordinates(_, f) => (f[0].value(t), f[1].value(t)),
            CurveSource::Spline(spline) => spline.sample(t, 0),
            CurveSource::Calculus(c, id) => calculus_sample(c, *id, t),
            CurveSource::ParametricDerivative(original) => {
                let (x, _) = original.value(t);
                let (dx, dy) = original.first(t);
                (x, dy / dx)
            }
            CurveSource::Dilated {
                original,
                ratio,
                center,
            } => {
                let (x, y) = original.value(t);
                (dilated(x, *ratio, center.0), dilated(y, *ratio, center.1))
            }
            CurveSource::Graph {
                construction,
                function,
                derivative,
            } => {
                let y = derivative.as_ref().map_or_else(
                    || {
                        construction
                            .function_value(*function, t)
                            .unwrap_or(f64::NAN)
                    },
                    |f| f.value(t),
                );
                (t, y)
            }
            CurveSource::Matrix {
                source, plan, zero, ..
            } => plan.value(source.value(t), *zero),
            CurveSource::Moved(original, map) => {
                let (x, y) = original.value(t);
                map.point(x, y)
            }
            CurveSource::Inverted {
                original,
                center,
                r2,
                ..
            } => inverted(original.value(t), *center, *r2),
            CurveSource::GraphImage {
                construction,
                function,
                map,
            } => (
                t,
                construction
                    .function_value(*function, map.preimage(t))
                    .map_or(f64::NAN, |y| map.image(y)),
            ),
            CurveSource::Boundary {
                construction,
                id,
                closed,
                ..
            } => boundary_point(construction, *id, *closed, t),
        }
    }

    pub(super) fn first(&self, t: f64) -> (f64, f64) {
        if !self.has_budget() {
            return (f64::NAN, f64::NAN);
        }
        match &self.source {
            CurveSource::Coordinates(_, f) => (f[0].slope(t), f[1].slope(t)),
            CurveSource::Spline(spline) => spline.sample(t, 1),
            CurveSource::Calculus(c, id) => {
                let x = |t| calculus_sample(c, *id, t).0;
                let y = |t| calculus_sample(c, *id, t).1;
                (slope(x, t), slope(y, t))
            }
            CurveSource::ParametricDerivative(original) => {
                let (dx, dy) = original.first(t);
                let (ddx, ddy) = original.second(t);
                (dx, (ddy * dx - ddx * dy) / (dx * dx))
            }
            CurveSource::Dilated {
                original, ratio, ..
            } => {
                let (dx, dy) = original.first(t);
                (ratio * dx, ratio * dy)
            }
            CurveSource::Graph {
                construction,
                function,
                derivative,
            } => {
                let evaluate = |x| {
                    construction
                        .function_value(*function, x)
                        .unwrap_or(f64::NAN)
                };
                let dy = derivative
                    .as_ref()
                    .map_or_else(|| slope(evaluate, t), |f| f.slope(t));
                (1.0, dy)
            }
            CurveSource::Matrix { source, plan, .. } => plan.first(source, t),
            CurveSource::Moved(original, map) => {
                let (dx, dy) = original.first(t);
                map.vector(dx, dy)
            }
            CurveSource::Inverted {
                original,
                center,
                r2,
            } => {
                let x = |t| inverted(original.value(t), *center, *r2).0;
                let y = |t| inverted(original.value(t), *center, *r2).1;
                (slope(x, t), slope(y, t))
            }
            CurveSource::GraphImage {
                construction,
                function,
                map,
            } => {
                let y = |t| {
                    construction
                        .function_value(*function, map.preimage(t))
                        .map_or(f64::NAN, |y| map.image(y))
                };
                (1.0, slope(y, t))
            }
            CurveSource::Boundary {
                construction,
                id,
                closed,
                ..
            } => boundary_direction(construction, *id, *closed, t),
        }
    }

    pub(super) fn second(&self, t: f64) -> (f64, f64) {
        if let CurveSource::Spline(spline) = &self.source {
            return spline.sample(t, 2);
        }
        (slope(|t| self.first(t).0, t), slope(|t| self.first(t).1, t))
    }

    pub(super) fn parameter_bounds(&self) -> (f64, f64) {
        (self.start, self.end)
    }

    pub(super) fn has_budget(&self) -> bool {
        crate::expr::work_done().wrapping_sub(self.work_at_start) < crate::expr::MAX_EVALUATION_WORK
    }

    pub(super) fn length(&self, start: f64, end: f64) -> f64 {
        let integrand = |t| {
            if !self.has_budget() {
                return f64::NAN;
            }
            let (x, y) = self.first(t);
            (x * x + y * y).sqrt()
        };
        super::elliptic::numeric_integration(&integrand, start, end).abs()
    }

    pub(super) fn closest(&self, (px, py): (f64, f64)) -> f64 {
        self.closest_from((px, py), self.start)
    }

    pub(super) fn closest_from(&self, (px, py): (f64, f64), seed: f64) -> f64 {
        let squared = |t| {
            if !self.has_budget() {
                return f64::NAN;
            }
            let (x, y) = self.value(t);
            let (dx, dy) = (x - px, y - py);
            dx * dx + dy * dy
        };
        closest_parameter(self.start, self.end, seed, squared)
    }
}

/// The same projection and branch selection for named and inline curves.
pub(super) fn closest_parameter(
    start: f64,
    end: f64,
    seed: f64,
    squared: impl Fn(f64) -> f64 + Copy,
) -> f64 {
    // GeoCurveCartesianND samples before refining one bracket.
    let step = (end - start) / 100.0;
    let mut t = start;
    let mut best = t;
    let mut distance = squared(t);
    for _ in 0..100 {
        t += step;
        let d = squared(t);
        if d < distance || distance.is_nan() {
            best = t;
            distance = d;
        }
    }
    let left = start.max(best - step);
    let right = end.min(best + step);
    let adjust = |t| {
        if t < start {
            t + (end - start)
        } else if t > end {
            t - (end - start)
        } else {
            t
        }
    };
    let result = adjust(minimum(left, right, squared));
    if seed < left || right < seed {
        let alternate = adjust(minimum(seed - step, seed + step, squared));
        if squared(alternate) < squared(result) + crate::tol::MIN_PRECISION / 2.0 {
            return alternate;
        }
    }
    result
}

/// Whether a transformation keeps a function a function: a dilation, a
/// translation and a mirror in a point act on the function itself.
pub(crate) fn keeps_function(transform: &ImageTransform) -> bool {
    matches!(
        transform,
        ImageTransform::Dilate { .. }
            | ImageTransform::Affine(Map::Translate { .. } | Map::Point { .. })
    )
}

/// The image of a function under transformations that keep it a function,
/// composed: `g(x) = gamma f(alpha x + beta) + delta`.
#[derive(Clone, Copy, Debug)]
struct FunctionMap {
    alpha: f64,
    beta: f64,
    gamma: f64,
    delta: f64,
}

impl FunctionMap {
    fn preimage(&self, x: f64) -> f64 {
        self.alpha * x + self.beta
    }

    fn image(&self, y: f64) -> f64 {
        self.gamma * y + self.delta
    }
}

/// The map of the argument and the affine map of the value that a
/// transformation keeping a function a function applies to it
/// (`Function.translate`, `GeoFunction.dilate`); `None` for a dilation by
/// zero, which leaves the function undefined.
fn function_maps(transform: &ImageTransform) -> Option<[(f64, f64); 2]> {
    match *transform {
        ImageTransform::Dilate { ratio, center } => {
            if zero_dilation(ratio) {
                return None;
            }
            // x -> (x + (sx r - sx)) / r;  y -> y r + (-sy r + sy)
            Some([
                (1.0 / ratio, (center.0 * ratio - center.0) / ratio),
                (ratio, -center.1 * ratio + center.1),
            ])
        }
        ImageTransform::Affine(Map::Translate { x, y }) => {
            // `Function.translate`: a shift of zero leaves the expression alone
            let argument = if x.abs() < STANDARD_PRECISION {
                (1.0, 0.0)
            } else {
                (1.0, -x)
            };
            let value = if y.abs() < STANDARD_PRECISION {
                (1.0, 0.0)
            } else {
                (1.0, y)
            };
            Some([argument, value])
        }
        // `GeoFunction.mirror(P)` is `dilate(-1, P)`
        // x -> (x + (qx * -1 - qx)) / -1, twice the centre less x
        ImageTransform::Affine(Map::Point { qx, qy }) => Some([(-1.0, 2.0 * qx), (-1.0, 2.0 * qy)]),
        _ => None,
    }
}

/// The first `leading` transformations of `image` composed into the map
/// of its function.
fn composed(c: &Construction, image: &Image, leading: usize) -> Option<FunctionMap> {
    let mut map = FunctionMap {
        alpha: 1.0,
        beta: 0.0,
        gamma: 1.0,
        delta: 0.0,
    };
    // a boolean function is only transformed in its argument
    let boolean = crate::expr::function_signature(c, image.source).is_some_and(|f| f.boolean);
    for transform in image.transforms().take(leading) {
        let [(pa, pb), (vg, vd)] = function_maps(transform)?;
        let value = if boolean { (1.0, 0.0) } else { (vg, vd) };
        map = FunctionMap {
            alpha: map.alpha * pa,
            beta: map.alpha * pb + map.beta,
            gamma: value.0 * map.gamma,
            delta: value.0 * map.delta + value.1,
        };
    }
    Some(map)
}

/// A sample of the image of a curve or of a function graph under the
/// transformations of its list, in the parameter range of the image.
pub(crate) fn sample_image(
    c: &Construction,
    image: &Image,
    start: f64,
    end: f64,
    parameter: f64,
) -> Option<(f64, f64)> {
    Some(Cartesian::image(c, image, start, end, MAX_CURVE_DEPTH)?.value(parameter))
}

impl Construction {
    /// `GeoFunction.value` of the image of a function under the
    /// transformations of its lists (`GeoFunction.dilate`, `translate` and
    /// `mirror`): the argument undoes each transformation from the outermost
    /// one, then every transformation maps the value. A dilation of factor
    /// zero leaves the function undefined.
    pub(crate) fn image_function_sample(&self, image: &Image, x: f64) -> Option<f64> {
        let argument = image_function_argument(image, x)?;
        let mut value = crate::expr::function_value(self, image.source, argument)?;
        let boolean =
            crate::expr::function_signature(self, image.source).is_some_and(|f| f.boolean);
        for transform in image.transforms() {
            // a boolean function is only dilated in its argument
            if boolean && !matches!(transform, ImageTransform::Affine(Map::Translate { .. })) {
                continue;
            }
            value = function_image(value, transform)?;
        }
        Some(value)
    }
}

pub(crate) fn image_function_argument(image: &Image, x: f64) -> Option<f64> {
    image.transforms().rev().try_fold(x, function_preimage)
}

/// The argument the image of a function reads for `x`: the transformation
/// undone.
fn function_preimage(argument: f64, transform: &ImageTransform) -> Option<f64> {
    match *transform {
        ImageTransform::Dilate { ratio, center } => {
            if zero_dilation(ratio) {
                return None;
            }
            Some(dilation_preimage(argument, ratio, center.0))
        }
        // `Function.translate`: a shift of zero leaves the expression alone
        ImageTransform::Affine(Map::Translate { x, .. }) => Some(if x.abs() < STANDARD_PRECISION {
            argument
        } else {
            argument - x
        }),
        // `GeoFunction.mirror(P)` is `dilate(-1, P)`
        ImageTransform::Affine(Map::Point { qx, .. }) => {
            Some(dilation_preimage(argument, -1.0, qx))
        }
        _ => None,
    }
}

/// The value of the image of a function under one transformation.
fn function_image(value: f64, transform: &ImageTransform) -> Option<f64> {
    match *transform {
        ImageTransform::Dilate { ratio, center } => {
            Some(value * ratio + (-center.1 * ratio + center.1))
        }
        ImageTransform::Affine(Map::Translate { y, .. }) => Some(if y.abs() < STANDARD_PRECISION {
            value
        } else {
            value + y
        }),
        ImageTransform::Affine(Map::Point { qy, .. }) => Some(-value + 2.0 * qy),
        _ => None,
    }
}

/// Half the number of pieces `plot` samples a curve with.
const PLOT_STEPS: u32 = 256;

/// The samples `plot` joins, in order and before clipping, under the same
/// expression allowance; `visit` can stop early.
pub fn plot_samples(
    c: &Construction,
    id: Id,
    visit: impl FnMut((f64, f64)) -> std::ops::ControlFlow<()>,
) {
    plot_samples_complete(c, id, visit);
}

/// Whether `visit` was called for the entire parameter interval.
pub fn plot_samples_complete(
    c: &Construction,
    id: Id,
    visit: impl FnMut((f64, f64)) -> std::ops::ControlFlow<()>,
) -> bool {
    visit_plot_samples(|| Cartesian::new(c, id), visit)
}

pub(crate) fn plot_image_samples(
    c: &Construction,
    image: &Image,
    start: f64,
    end: f64,
    visit: impl FnMut((f64, f64)) -> std::ops::ControlFlow<()>,
) -> bool {
    visit_plot_samples(
        || Cartesian::image(c, image, start, end, MAX_CURVE_DEPTH),
        visit,
    )
}

fn visit_plot_samples<'a>(
    curve: impl FnOnce() -> Option<Cartesian<'a>>,
    mut visit: impl FnMut((f64, f64)) -> std::ops::ControlFlow<()>,
) -> bool {
    let deadline = crate::expr::work_done().saturating_add(crate::plot::DRAW_DEADLINE);
    crate::expr::with_work_deadline(deadline, || {
        let Some(curve) = curve() else {
            return false;
        };
        let sample = |i: u32| {
            let f = f64::from(i) / f64::from(2 * PLOT_STEPS);
            curve.value(curve.start * (1.0 - f) + curve.end * f)
        };
        if visit(sample(0)).is_break() {
            return false;
        }
        for i in 1..=PLOT_STEPS {
            if crate::expr::work_done() >= deadline || !curve.has_budget() {
                return false;
            }
            if visit(sample(2 * i - 1)).is_break() || visit(sample(2 * i)).is_break() {
                return false;
            }
        }
        crate::expr::work_done() < deadline && curve.has_budget()
    })
}

/// Samples a Cartesian curve with one shared expression allowance and clips
/// each continuous run to the frame.
pub fn plot(c: &Construction, id: Id, frame: &crate::plot::Frame) -> Vec<crate::plot::Path> {
    let deadline = crate::expr::work_done().saturating_add(crate::plot::DRAW_DEADLINE);
    crate::expr::with_work_deadline(deadline, || {
        let Some(curve) = Cartesian::new(c, id) else {
            return Vec::new();
        };
        plot_parametric(
            frame,
            (curve.start, curve.end),
            |t| Some(curve.value(t)),
            || curve.has_budget(),
        )
    })
}

/// The same plot with the label of the first drawn point, for the curve cache.
pub fn draw(c: &Construction, id: Id, frame: &crate::plot::Frame) -> crate::plot::function::Plot {
    let deadline = crate::expr::work_done().saturating_add(crate::plot::DRAW_DEADLINE);
    crate::expr::with_work_deadline(deadline, || {
        let Some(curve) = Cartesian::new(c, id) else {
            return crate::plot::function::Plot::default();
        };
        if !frame.resolves() {
            return crate::plot::function::Plot::default();
        }
        let mut sample = |t| {
            if crate::expr::work_done() >= deadline || !curve.has_budget() {
                return [f64::NAN; 2];
            }
            let (x, y) = curve.value(t);
            [x, y]
        };
        crate::plot::function::parametric(&mut sample, frame, (curve.start, curve.end))
    })
}

/// Samples one parametric curve within the work deadline of the caller
/// (`with_work_deadline`).
pub(crate) fn plot_parametric(
    frame: &crate::plot::Frame,
    (start, end): (f64, f64),
    sample: impl Fn(f64) -> Option<(f64, f64)>,
    available: impl Fn() -> bool,
) -> Vec<crate::plot::Path> {
    const STEPS: u32 = PLOT_STEPS;
    if !frame.resolves() {
        return Vec::new();
    }
    let point = |i: u32| {
        let f = f64::from(i) / f64::from(2 * STEPS);
        sample(start * (1.0 - f) + end * f).unwrap_or((f64::NAN, f64::NAN))
    };
    let mut cutter = crate::plot::Cutter::new(frame);
    cutter.move_to(point(0));
    for i in 1..=STEPS {
        if crate::expr::work_done() >= crate::expr::work_deadline() || !available() {
            break;
        }
        cutter.line_to(point(2 * i - 1));
        cutter.line_to(point(2 * i));
    }
    cutter.finish()
}

impl Construction {
    /// Whether a piece between two consecutive samples that [`plot`] draws
    /// through (a nonfinite sample breaks the run) satisfies `meets`; within
    /// one evaluation allowance, so a hit test costs no more than a draw.
    pub fn curve_any_piece(
        &self,
        id: Id,
        mut meets: impl FnMut((f64, f64), (f64, f64)) -> bool,
    ) -> bool {
        const PIECES: u32 = 512;
        let Some(curve) = Cartesian::new(self, id) else {
            return false;
        };
        let mut previous: Option<(f64, f64)> = None;
        for i in 0..=PIECES {
            if !curve.has_budget() {
                return false;
            }
            let f = f64::from(i) / f64::from(PIECES);
            let at = Some(curve.value(curve.start * (1.0 - f) + curve.end * f))
                .filter(|&(x, y)| x.is_finite() && y.is_finite());
            if let (Some(a), Some(b)) = (previous, at) {
                if meets(a, b) {
                    return true;
                }
            }
            previous = at;
        }
        false
    }

    /// Recover a saved ClosestPoint parameter for checking the live
    /// coordinates and their readers, before XML runs the minimizer again.
    /// The old parameter itself is not part of the file.
    pub(crate) fn saved_curve_parameter(
        &self,
        path: Id,
        source: (f64, f64),
        saved: (f64, f64),
        same_distance: bool,
    ) -> Option<(f64, (f64, f64))> {
        let curve = Cartesian::new(self, path)?;
        let (start, end) = curve.parameter_bounds();
        if !(start.is_finite() && end.is_finite() && start <= end) {
            return None;
        }
        let distance = |(x, y): (f64, f64)| (source.0 - x).hypot(source.1 - y);
        let fresh = || {
            let t = curve.closest(source);
            let xy = curve.value(t);
            curve.has_budget().then_some((t, xy))
        };
        // A live search can finish near an endpoint while a fresh seed
        // is already there. In this direction require the search result.
        if !same_distance && distance(saved) >= crate::tol::MIN_PRECISION {
            return fresh();
        }
        let mut t = curve.closest(saved);
        for _ in 0..4 {
            if !t.is_finite() || !curve.has_budget() {
                return None;
            }
            let (x, y) = curve.value(t);
            let (dx, dy) = curve.first(t);
            let correction = ((saved.0 - x) * dx + (saved.1 - y) * dy) / (dx * dx + dy * dy);
            if !correction.is_finite() || correction == 0. {
                break;
            }
            t = (t + correction).clamp(start, end);
        }
        let foot = curve.value(t);
        let d = distance(foot);
        // In the reverse direction, GeoCurveCartesianND keeps its path
        // parameter without running the minimizer. Match the retention
        // check in curve_point_parameter. The caller verifies the exact
        // foot and all dependents against the file at the normal tolerance.
        if d < crate::tol::MIN_PRECISION && curve.has_budget() {
            return Some((t, foot));
        }
        if !same_distance {
            return fresh();
        }
        // Equal distance alone accepts points off the path and small
        // changes along it. A saved minimum must also be locally minimal
        // within ExtremumFinder's final bracket, allowing roundoff on a
        // flat minimum. The reader still checks both coordinates at 1e-9.
        let step = 2.0 * (1.2e-16_f64.sqrt() * t.abs() + crate::tol::MIN_PRECISION / 3.0);
        // An endpoint can hide the closer side of the bracket. Verify
        // the search from the recovered parameter instead of dropping
        // the probe that would have landed outside the domain.
        if t - step < start || t + step > end {
            let t = curve.closest_from(source, t);
            let xy = curve.value(t);
            return curve.has_budget().then_some((t, xy));
        }
        let roundoff = 16.0 * f64::EPSILON * d.max(1.0);
        for u in [t - step, t + step] {
            if distance(curve.value(u)) + roundoff < d {
                return None;
            }
        }
        (curve.has_budget() && d.is_finite()).then_some((t, foot))
    }

    /// Evaluates a Cartesian curve at its parameter and keeps finite points.
    pub fn curve_point(&self, id: Id, parameter: f64) -> Option<(f64, f64)> {
        self.curve_sample(id, parameter)
            .filter(|&(x, y)| x.is_finite() && y.is_finite())
    }

    /// Evaluates a Cartesian curve at its parameter, including nonfinite coordinates.
    pub fn curve_sample(&self, id: Id, parameter: f64) -> Option<(f64, f64)> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.curve_sample(output, parameter);
        }
        Some(Cartesian::new(self, id)?.value(parameter))
    }
}

/// Both coordinates of the calculus-backed curve `id` at `t`: the two
/// derivative trees of its record.
fn calculus_sample(c: &Construction, id: Id, t: f64) -> (f64, f64) {
    match c.calculus_record(id) {
        Some(record) => {
            let x = record
                .tree
                .as_ref()
                .map_or(f64::NAN, |e| crate::expr::sample_tree(c, e, t));
            let y = record
                .tree2
                .as_ref()
                .map_or(f64::NAN, |e| crate::expr::sample_tree(c, e, t));
            (x, y)
        }
        None => (f64::NAN, f64::NAN),
    }
}

/// `ExtremumFinder.findMinimum` with `Kernel.MIN_PRECISION`, NaN when the
/// search fails.
fn minimum(left: f64, right: f64, f: impl Fn(f64) -> f64) -> f64 {
    super::optimize::local_min(left, right, crate::tol::MIN_PRECISION, f).unwrap_or(f64::NAN)
}

#[test]
fn tangent_stationary_search_stays_within_the_presentation_allowance() {
    let c = crate::script::load("f(x) = tan(x)").unwrap();
    let f = c.id("f").unwrap();
    let before = crate::expr::work_done();
    let (x, y) = closest_graph(&c, f, (2., 7.), true).unwrap();
    let used = crate::expr::work_done() - before;
    assert!(used <= 2048, "used {used} for ({x}, {y})");
    assert!((x - 4.5694413091133965).abs() <= 1e-9);
    assert!((y - 6.947852655541505).abs() <= 1e-9);
}
