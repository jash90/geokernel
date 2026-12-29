//! Construction kernel: a dependency graph of geometric objects.
//!
//! Every object is either *free* (a point or a number the user can change)
//! or *dependent* (defined by a rule over other objects). New definitions
//! read earlier objects. A redefinition can change the evaluation order
//! while keeping the same object IDs.
//!
//! When a free object changes, only its descendants are recomputed, in
//! dependency order, and a branch is cut as soon as a recomputed value turns
//! out to be unchanged.
//!
//! # Definitions with any number of parents
//!
//! [`Def`] and [`Value`] are `Copy` and have a fixed size, so a definition
//! that reads any number of objects (the vertices of a polygon, for example)
//! keeps them in a side table of the construction and holds an [`IdList`],
//! a small `Copy` handle to one stored list:
//!
//! - [`Construction::add_with_list`] stores the list, passes its handle to a
//!   closure that makes the definition, and adds the object. When the object
//!   is rejected the list is removed again, so a failed call leaves the
//!   construction as it was.
//! - [`Construction::list`] reads a stored list back.
//! - [`Def::list`] gives the handle a definition holds, and [`Def::with_list`]
//!   replaces it. To copy such a definition into another construction, store
//!   `list(h)` there with `add_with_list` and pass `def.with_list(new_h)`.
//!
//! Stored lists never change. The objects of a list are parents like any
//! other: they are linked into the dependency graph when the object is added,
//! so incremental updates treat them exactly like fixed parents.

#[path = "algo/angle.rs"]
pub mod angle;
pub mod animation;
pub mod appearance;
mod arbitrary;
#[path = "algo/axis.rs"]
mod axis;
pub mod chart_parts;
pub mod chart_redefinition;
#[path = "control.rs"]
pub mod control;
#[cfg(test)]
mod equation_redefinition_tests;
pub mod image;
#[path = "algo/locus.rs"]
pub mod locus;
#[cfg(test)]
mod locus_driver_tests;
mod locus_drivers;
pub use locus_drivers::LocusReader;
pub mod output_labels;
mod parsed_inputs;
mod protocol;
mod random;
mod rigid;
mod slider;
/// A slider endpoint no longer gives a number. During a redefinition
/// replay this can be reported before the other slider inputs are read.
pub const INVALID_SLIDER_ENDPOINT: &str = "endpoint is not a supported number expression";
#[cfg(test)]
mod slider_redefinition_tests;
pub mod tangent_pairs;
pub mod text;
pub mod tools;
mod turn;
pub mod turtle;
pub mod vector_starts;
#[path = "algo/views.rs"]
pub(crate) mod views;

use self::angle::{AngleDef, AngleGeometry, AngleSource, AngleStyle};
use self::locus::{LocusData, LocusDef};
use crate::algo::analysis::{AnalysisCache, AnalysisDef};
use crate::algo::arc::{ArcData, ArcDef};
use crate::algo::calculus::{CalcRecord, CalculusDef};
use crate::algo::conic::ConicDef;
use crate::algo::conic_nd::{ConicData, ConicType};
use crate::algo::conic_parts::ConicPartDef;
use crate::algo::general_conic::GeneralConicDef;
use crate::algo::intersect::common_tangents::{CommonTangentState, SavedContact};
use crate::algo::intersect::{
    boundary::BoundaryDef,
    line_conic_state::{LineConicDef, LineConicState},
    pair::{PairDef, PairState},
    tangent_state::{TangentDef, TangentState},
};
use crate::algo::lines::{CommonTangentDef, LineDef};
use crate::algo::measure::MeasureDef;
use crate::algo::optimize::OptimizeDef;
use crate::algo::path::{ListPaths, PathDef, PathState};
use crate::algo::point::PointDef;
use crate::algo::polygon::PolygonDef;
use crate::algo::predicate::PredicateDef;
use crate::algo::transform::TransformDef;
use crate::algo::vector::VectorDef;
use crate::algo::{
    self, check_index, join, line_through, Group, Parents, CIRCLE, LINE, NUMBER, POINT,
};
use crate::expr::{self, ExprDef};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};
use std::fmt;
use std::sync::{Arc, Mutex, Weak};

/// Handle of an object inside one [`Construction`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub(crate) usize);

impl Id {
    /// The slot of a constructed object. Built-in axes have reserved ids
    /// outside the range of construction slots.
    pub fn index(self) -> usize {
        self.0
    }
}

/// Handle of a list of objects stored in one [`Construction`] (see
/// [`Construction::add_with_list`]).
///
/// A handle is only meaningful in the construction that stored the list. A
/// construction checks only that a handle lies within its own lists:
/// [`Construction::list`] reads a handle beyond them as an empty list, and
/// adding a definition with such a handle fails. A handle from another
/// construction that happens to lie within the lists reads whatever objects
/// are stored there. Several definitions may share one handle; a list that
/// no definition reads any more stays stored and does no harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IdList {
    start: u32,
    len: u32,
}

impl IdList {
    /// How many objects the list holds.
    pub fn len(self) -> usize {
        self.len as usize
    }

    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    fn range(self) -> std::ops::Range<usize> {
        self.start as usize..self.start as usize + self.len as usize
    }
}

/// What an object is, independent of whether it is currently defined.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Point,
    Line,
    Segment,
    Circle,
    Number,
    /// An angle in radians, with its scalar stored in `Value::Number`.
    Angle,
    Vector,
    Ray,
    /// A true or false answer, such as the result of `AreCollinear`.
    Boolean,
    /// A function of `x`, `f(x) = ...`; see [`Construction::function_value`].
    Function,
    /// Text produced by an expression, read with [`Construction::text`].
    Text,
    /// A scalar function of two coordinates, such as one side of an equation.
    FunctionNVar,
    Polygon,
    PolyLine,
    /// A list of values such as `{1, 2, 3}`. Read its elements with
    /// [`Construction::elements`].
    List,
    /// A general conic (`Conic`, `Ellipse`, `Hyperbola`, `Parabola` and
    /// their images); its state is read with [`Construction::conic`].
    Conic,
    /// An arc of a circle or conic; its state is read with
    /// [`Construction::arc`].
    Arc,
    /// A sector of a circle or conic, read like an arc.
    Sector,
    /// The path a point traces while another point moves along a path or a
    /// slider runs through its interval; its points are read with
    /// [`Construction::locus`].
    Locus,
    Curve,
    ImplicitCurve,
    Button,
    InputBox,
    Image,
    PieChart,
    /// A freehand stroke of lines and cubic pieces, frozen at creation;
    /// its points are read with [`Construction::stroke`].
    PenStroke,
}

// The class names used by GeoList.getTypeStringForXML and GeoFactory.
// A cleared list has no coordinates from which to distinguish a circle.
const LIST_TYPES: &[(Kind, &str)] = &[
    (Kind::Point, "point"),
    (Kind::Vector, "vector"),
    (Kind::Number, "numeric"),
    (Kind::Angle, "angle"),
    (Kind::Boolean, "boolean"),
    (Kind::Text, "text"),
    (Kind::Function, "function"),
    (Kind::FunctionNVar, "functionnvar"),
    (Kind::List, "list"),
    (Kind::Line, "line"),
    (Kind::Segment, "segment"),
    (Kind::Ray, "ray"),
    (Kind::Conic, "conic"),
    (Kind::Polygon, "polygon"),
    (Kind::PolyLine, "polyline"),
    (Kind::Curve, "curvecartesian"),
];

impl Kind {
    /// The class name saved for a list without a first element.
    pub fn list_type_name(self) -> Option<&'static str> {
        let kind = if self == Self::Circle {
            Self::Conic
        } else {
            self
        };
        LIST_TYPES
            .iter()
            .find_map(|&(k, name)| (k == kind).then_some(name))
    }

    /// The supported GeoFactory classes of elements in an empty list.
    pub fn from_list_type(name: &str) -> Option<Self> {
        LIST_TYPES
            .iter()
            .find_map(|&(k, n)| (n == name).then_some(k))
    }

    /// Whether this kind can supply a scalar number.
    pub const fn is_number(self) -> bool {
        matches!(self, Self::Number | Self::Angle)
    }

    /// Whether the object is a `LimitedPath`: a segment, a ray, an arc or
    /// a sector, whose intersections may be limited to the object itself.
    pub const fn is_limited_path(self) -> bool {
        matches!(self, Self::Segment | Self::Ray | Self::Arc | Self::Sector)
    }
}

/// The kinds of [`Kind::is_limited_path`].
pub const LIMITED_PATHS: &[Kind] = &[Kind::Segment, Kind::Ray, Kind::Arc, Kind::Sector];

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Point => "point",
            Kind::Line => "line",
            Kind::Segment => "segment",
            Kind::Circle => "circle",
            Kind::Number => "number",
            Kind::Angle => "angle",
            Kind::Vector => "vector",
            Kind::Ray => "ray",
            Kind::Boolean => "boolean",
            Kind::Function => "function",
            Kind::Text => "text",
            Kind::FunctionNVar => "function_nvar",
            Kind::Polygon => "polygon",
            Kind::PolyLine => "polyline",
            Kind::List => "list",
            Kind::Conic => "conic",
            Kind::Arc => "arc",
            Kind::Sector => "sector",
            Kind::Locus => "locus",
            Kind::Curve => "curve",
            Kind::ImplicitCurve => "implicit",
            Kind::Button => "button",
            Kind::InputBox => "input box",
            Kind::Image => "image",
            Kind::PieChart => "pie chart",
            Kind::PenStroke => "pen stroke",
        })
    }
}

/// Current numeric state of an object.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Point {
        x: f64,
        y: f64,
    },
    /// Raw coordinates of a projective point, returned by `Construction::stored_value`.
    #[doc(hidden)]
    HomogeneousPoint {
        x: f64,
        y: f64,
        z: f64,
    },
    /// A direction classified before GeoGebra rescales its raw weight to one.
    #[doc(hidden)]
    NormalizedPointAtInfinity {
        x: f64,
        y: f64,
    },
    /// `a*x + b*y + c = 0` with the raw coefficients GeoGebra's `GeoLine`
    /// holds (its `x`, `y`, `z`) for the same definition. They are not
    /// normalised: the algorithm that makes the line decides their scale, and
    /// GeoGebra's zero and equality tests on lines depend on it. `(a, b)` is
    /// never zero (a line with both zero is undefined). The line's direction
    /// is `(b, -a)`. [`Value::unit_line`] gives the form with `(a, b)` of
    /// unit length.
    Line {
        a: f64,
        b: f64,
        c: f64,
    },
    /// Stored coefficients of an undefined line whose direction is still observable.
    #[doc(hidden)]
    UndefinedLine {
        a: f64,
        b: f64,
        c: f64,
    },
    Segment {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
    },
    /// A number. It is never NaN (that is [`Value::Undefined`]) but may be
    /// `∞` or `-∞`, which the reference keeps as a defined value.
    Number(f64),
    Vector {
        x: f64,
        y: f64,
    },
    /// A ray from the start point `(x, y)` along the line `a*x + b*y + c = 0`,
    /// stored like [`Value::Line`]; it points along the direction `(b, -a)`.
    Ray {
        x: f64,
        y: f64,
        a: f64,
        b: f64,
        c: f64,
    },
    /// A boolean object. GeoGebra's `GeoBoolean` is undefined only for the
    /// prover's "unknown" answer, so the kernel reports `Undefined` only when
    /// a predicate cannot decide.
    Bool(bool),
    Button,
    InputBox,
    Image,
    PieChart,
    /// A defined function; its values come from
    /// [`Construction::function_value`].
    Function,
    /// The parameter interval of a defined Cartesian curve.
    ImplicitCurve,
    Curve {
        start: f64,
        end: f64,
    },
    Text,
    FunctionNVar,
    /// A polygon with its signed area: positive when the vertices run
    /// counter-clockwise. The vertices are not copied into the value; read
    /// them with [`Construction::vertices`].
    Polygon {
        area: f64,
    },
    /// A polyline with its length. Its vertices are read with
    /// [`Construction::vertices`] like those of a polygon.
    PolyLine {
        length: f64,
    },
    /// A list with its number of elements. The elements are not copied
    /// into the value; read them with [`Construction::elements`].
    List {
        len: u32,
    },
    /// A defined general conic of type `ty`. Its matrix and parts are not
    /// copied into the value; read them with [`Construction::conic`].
    Conic {
        ty: ConicType,
    },
    /// A defined arc with its length. Its conic and parameters are read
    /// with [`Construction::arc`].
    Arc {
        length: f64,
    },
    /// A defined sector with its area, read like an arc.
    Sector {
        area: f64,
    },
    /// A defined locus with its number of points. The points are not
    /// copied into the value; read them with [`Construction::locus`].
    Locus {
        len: u32,
    },
    /// A defined pen stroke with its number of points, subpath breaks
    /// included. The points are read with [`Construction::stroke`].
    PenStroke {
        len: u32,
    },
    /// The object does not exist for the current positions
    /// (for example two circles that no longer meet).
    Undefined,
}

impl Value {
    /// `GeoPoint.updateCoords` makes the scale positive for finite points.
    pub(crate) fn homogeneous_point(x: f64, y: f64, z: f64) -> Self {
        if x.is_nan() || y.is_nan() || z.is_nan() {
            return Self::Undefined;
        }
        let (x, y, z) = if z < 0.0 && !point_at_infinity(x, y, z) {
            (-x, -y, -z)
        } else {
            (x, y, z)
        };
        if z == 1.0 && x.is_finite() && y.is_finite() {
            Self::Point { x, y }
        } else {
            Self::HomogeneousPoint { x, y, z }
        }
    }

    pub(crate) fn point_coords(self) -> Option<(f64, f64, f64)> {
        match self {
            Self::Point { x, y } | Self::NormalizedPointAtInfinity { x, y } => Some((x, y, 1.0)),
            Self::HomogeneousPoint { x, y, z } => Some((x, y, z)),
            _ => None,
        }
    }

    pub(crate) fn cartesian(self) -> Self {
        match self {
            Self::HomogeneousPoint { x, y, z } if !point_at_infinity(x, y, z) => {
                let (x, y) = (x / z, y / z);
                if x.is_finite() && y.is_finite() {
                    return Self::Point { x, y };
                }
                Self::Undefined
            }
            Self::HomogeneousPoint { .. }
            | Self::NormalizedPointAtInfinity { .. }
            | Self::UndefinedLine { .. } => Self::Undefined,
            Self::Ray { x, y, a, b, c }
                if !x.is_finite() || !y.is_finite() || !algo::line_is_defined([a, b, c]) =>
            {
                Self::Undefined
            }
            _ => self,
        }
    }

    pub fn is_defined(&self) -> bool {
        !matches!(self, Value::Undefined | Value::UndefinedLine { .. })
    }

    /// For a line, `(a, b, c)` scaled so that `(a, b)` has length 1, with the
    /// same orientation. Returns `None` if the normalized line has no finite
    /// representation, or the value is another kind.
    pub fn unit_line(&self) -> Option<(f64, f64, f64)> {
        match *self {
            Value::Line { a, b, c } if c.is_finite() => {
                let [a, b, c] = crate::algo::unit_normal_coefficients([a, b, c])?;
                c.is_finite().then_some((a, b, c))
            }
            _ => None,
        }
    }

    /// Whether `other` is this value bit for bit. Unlike `==` it tells `0`
    /// from `-0`: a dependent `1 / v` turns that sign into the sign of an
    /// infinity, so the update must not take the two for the same value.
    pub(crate) fn identical(&self, other: &Value) -> bool {
        fn parts(v: &Value) -> [f64; 5] {
            match *v {
                Value::Point { x, y } | Value::Vector { x, y } => [x, y, 0.0, 0.0, 0.0],
                Value::HomogeneousPoint { x, y, z } => [x, y, z, 0.0, 0.0],
                Value::NormalizedPointAtInfinity { x, y } => [x, y, 1.0, 0.0, 0.0],
                Value::Line { a, b, c } | Value::UndefinedLine { a, b, c } => [a, b, c, 0.0, 0.0],
                Value::Segment { x1, y1, x2, y2 } => [x1, y1, x2, y2, 0.0],
                Value::Circle { cx, cy, r } => [cx, cy, r, 0.0, 0.0],
                Value::Ray { x, y, a, b, c } => [x, y, a, b, c],
                Value::Curve { start, end } => [start, end, 0.0, 0.0, 0.0],
                Value::Number(v)
                | Value::Polygon { area: v }
                | Value::PolyLine { length: v }
                | Value::Arc { length: v }
                | Value::Sector { area: v } => [v, 0.0, 0.0, 0.0, 0.0],
                Value::Bool(_)
                | Value::Button
                | Value::InputBox
                | Value::Image
                | Value::PieChart
                | Value::Function
                | Value::Text
                | Value::FunctionNVar
                | Value::List { .. }
                | Value::Conic { .. }
                | Value::Locus { .. }
                | Value::PenStroke { .. }
                | Value::ImplicitCurve
                | Value::Undefined => [0.0; 5],
            }
        }
        let both_undefined_lines = matches!(
            (self, other),
            (Self::UndefinedLine { .. }, Self::UndefinedLine { .. })
        );
        (self == other || both_undefined_lines)
            && parts(self).map(f64::to_bits) == parts(other).map(f64::to_bits)
    }

    fn is_valid(&self) -> bool {
        match *self {
            Value::Point { x, y } | Value::NormalizedPointAtInfinity { x, y } => {
                !(x.is_nan() || y.is_nan())
            }
            Value::HomogeneousPoint { x, y, z } => !(x.is_nan() || y.is_nan() || z.is_nan()),
            Value::Line { a, b, c } => a.is_finite() && b.is_finite() && c.is_finite(),
            Value::Segment { x1, y1, x2, y2 } => {
                x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite()
            }
            Value::Circle { cx, cy, r } => cx.is_finite() && cy.is_finite() && !r.is_nan(),
            Value::Number(v) => !v.is_nan(),
            Value::Vector { x, y } => !(x.is_nan() || y.is_nan()),
            Value::Ray { x, y, a, b, c } => {
                [a, b, c].into_iter().all(f64::is_finite)
                    && (x.is_finite() && y.is_finite() || x == f64::INFINITY && y == f64::INFINITY)
            }
            Value::Bool(_) | Value::Button | Value::InputBox | Value::Image | Value::PieChart => {
                true
            }
            Value::Polygon { area } => area.is_finite(),
            Value::PolyLine { length } => length.is_finite(),
            Value::Arc { length } => length.is_finite(),
            Value::Sector { area } => area.is_finite(),
            Value::Curve { start, end } => start.is_finite() && end.is_finite(),
            Value::Function
            | Value::Text
            | Value::FunctionNVar
            | Value::ImplicitCurve
            | Value::List { .. }
            | Value::Conic { .. }
            | Value::Locus { .. }
            | Value::PenStroke { .. }
            | Value::UndefinedLine { .. }
            | Value::Undefined => true,
        }
    }
}

/// The hidden label of an output whose label was freed.
fn freed_label(id: Id) -> String {
    format!("\0freed{}", id.0)
}

/// Starts the hidden label of a first output whose label was freed.
const FREED_OWNER: &str = "\0freed owner ";

fn freed_owner_label(label: &str) -> String {
    format!("{FREED_OWNER}{label}")
}

/// `DoubleUtil.isEpsilon(z, x, y)` for non-NaN homogeneous coordinates.
pub(crate) fn point_at_infinity(x: f64, y: f64, z: f64) -> bool {
    let tol = crate::tol::STANDARD_PRECISION;
    z.abs() <= tol && z.abs() <= x.abs() * tol && z.abs() <= y.abs() * tol
}

/// The value of a record-backed calculus object once its record is stored:
/// a function whose tree the bound on the records left empty is undefined.
fn capped(d: &CalculusDef, record: &CalcRecord, value: Value) -> Value {
    match (
        value,
        d.keeps_tree(),
        record.tree.is_none() && record.samples.is_empty(),
    ) {
        (Value::Function, true, true) => Value::Undefined,
        (value, ..) => value,
    }
}

/// The mark of a command call among the construction sources.
const COMMAND_SOURCE: char = '\u{1}';

/// How an object is defined.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Def {
    /// The built-in horizontal coordinate axis.
    XAxis,
    /// The built-in vertical coordinate axis.
    YAxis,
    /// A point the user can drag.
    FreePoint {
        x: f64,
        y: f64,
    },
    /// A number the user can change (a slider).
    Number(f64),
    Boolean(bool),
    /// A geometric `If`: condition and alternative pairs, then an optional else object.
    Conditional {
        args: IdList,
        kind: Kind,
    },
    Button,
    InputBox(Option<Id>),
    Image(IdList),
    Chart(algo::charts::ChartDef),
    /// `Sequence` or `Zip` of an expression that makes a geometric object
    /// by a command; its elements are kept by the construction.
    Walk(algo::walk::WalkDef),
    /// A pen stroke; its frozen points are kept by the construction (see
    /// [`Construction::stroke`]) and it reads no objects.
    PenStroke,
    /// A turtle, a point that commands move; its state is kept by the
    /// construction (see [`Construction::turtle`]).
    Turtle,
    /// A free angle in radians, such as `c = 30°`: a number the user can
    /// change that `floor`, `ceil` and `round` treat in whole degrees
    /// (GeoGebra's independent `GeoAngle`).
    Angle(f64),
    /// Line through two points.
    Line(Id, Id),
    /// Segment between two points.
    Segment(Id, Id),
    Midpoint(Id, Id),
    /// Distance between two points.
    Distance(Id, Id),
    /// Line through a point, perpendicular to a line or segment.
    Perpendicular {
        through: Id,
        to: Id,
    },
    /// Line through a point, parallel to a line or segment.
    Parallel {
        through: Id,
        to: Id,
    },
    /// Circle with a centre, passing through a point.
    CircleThrough {
        center: Id,
        through: Id,
    },
    /// Circle with a centre and a radius given by a number object.
    CircleRadius {
        center: Id,
        radius: Id,
    },
    IntersectLines(Id, Id),
    /// `which` is 0 or 1: the first or second point along the line's direction.
    IntersectLineCircle {
        line: Id,
        circle: Id,
        which: u8,
    },
    /// `which` is 0 or 1: the point to the left or to the right of the
    /// direction from the first centre to the second. `special` is state of
    /// the intersection from the moment it was created: whether the circles
    /// had a common point by construction then. A new intersection passes
    /// `None` and [`Construction::add`] decides it; a definition read back
    /// with [`Construction::def`] carries the decision, and `add` keeps it,
    /// so a construction rebuilt from its definitions is the same. `add` also
    /// gives a second intersection of the same circles the order and the flag
    /// of the first.
    IntersectCircles {
        c1: Id,
        c2: Id,
        which: u8,
        special: Option<bool>,
    },
    /// One output of two conics, with its branch history in the construction.
    IntersectConics(PairDef),
    /// One labelled or selected output of an intersection of a carrier and conic.
    IntersectLineConic(LineConicDef),
    /// One output of an intersection with a polygon or polyline.
    IntersectBoundary(BoundaryDef),
    /// Bisectors and tangents.
    Lines(LineDef),
    /// Circles and their parts.
    Conic(ConicDef),
    /// Numbers measured on objects.
    Measure(MeasureDef),
    /// An angle command, a styled angle, or the point made by a fixed angle.
    AngleObject(AngleDef),
    /// Reflections, rotations and dilations.
    Transform(TransformDef),
    /// Vectors, rays and translations.
    Vector(VectorDef),
    /// Boolean tests such as `AreCollinear`.
    Predicate(PredicateDef),
    /// `Prove` and `ProveDetails`; the construction keeps the result (see
    /// [`Construction::proof`]).
    Prove(algo::prover::ProveDef),
    /// Points from `ClosestPoint` and `Trilinear`.
    Point(PointDef),
    /// An arithmetic expression; the tree is kept by the construction, so
    /// this handle is valid only there. Rebuild it elsewhere with
    /// [`Construction::expression`] and [`Construction::add_expression`].
    Expr(ExprDef),
    /// Polygons, polylines and what is measured on them.
    Polygon(PolygonDef),
    /// General conics and transformations of conics; the construction keeps
    /// a [`ConicData`] record for each (see [`Construction::conic`]).
    GeneralConic(GeneralConicDef),
    /// Objects computed from a general conic, such as its intersection
    /// points with a line.
    ConicPart(ConicPartDef),
    /// Points on paths and their parameters; a point on a path keeps a
    /// [`PathState`] in the construction (see [`Construction::path_state`]).
    Path(PathDef),
    /// Arcs and sectors and what is measured on them; an arc or sector
    /// keeps an [`ArcData`] record in the construction (see
    /// [`Construction::arc`]).
    Arc(ArcDef),
    /// `Locus(Q, P)` and `Locus(Q, slider)`; the construction keeps the
    /// points of each locus (see [`Construction::locus`]).
    Locus(LocusDef),
    /// `Maximize(dep, indep)` / `Minimize(dep, indep)` over a bounded
    /// number; the search itself runs in
    /// [`algo::optimize::record`], as a locus record does.
    Optimize(OptimizeDef),
    /// A locus built from points or a segment graph.
    Discrete(algo::discrete::DiscreteDef),
    /// A point, number or circle computed from a function or curve.
    Analysis(AnalysisDef),
    /// A line or conic defined by an equation in `x` and `y`
    /// (`a: 2x + 3y = 6`, `y = m x + b`); the construction keeps the trees
    /// of its coefficients (see [`crate::expr`]). Like [`Def::Expr`], the
    /// handle is valid only in the construction that made it.
    Equation(EquationDef),
    /// Handle for a polynomial curve or a variable-degree equation.
    ImplicitCurve(u32),
    /// The calculus commands of the function group: the integrals, the
    /// derivatives, the Riemann sums and the polynomial queries. An
    /// object whose value samples a tree keeps it in the construction's
    /// calculus records (see [`Construction::calculus_record`]). The
    /// objects it reads are `u32` indices, so the five inputs of a sum
    /// still fit the fixed size of a definition.
    Calculus(CalculusDef),
    /// A result copied from a custom tool's private construction.
    ToolOutput {
        kind: Kind,
        inputs: IdList,
        invocation: u32,
        output: u32,
    },
}

/// A line or conic defined by an equation in `x` and `y`: which of the two
/// it is, and where the construction keeps its coefficient trees (see
/// [`Construction::equation_coefficients`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EquationDef {
    pub(crate) conic: bool,
    pub(crate) index: u32,
}

impl EquationDef {
    /// Whether the equation makes a conic; a line otherwise.
    pub fn is_conic(&self) -> bool {
        self.conic
    }
}

/// The record of one [`Def::Equation`] object: the indices of the entries
/// of its coefficient trees, three for a line and six for a conic, in the
/// equation form's order.
#[derive(Clone, Debug, PartialEq)]
pub struct EquationRecord {
    pub(crate) coeffs: Vec<u32>,
    pub(crate) sides: [u32; 2],
    pub(crate) has_explicit_body: bool,
}

/// The presentation of a line or conic, independent of its coefficients.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EquationForm {
    Implicit,
    Explicit,
    General,
    Specific,
    Parametric(String),
    User,
    Vertex,
    Conic,
}

impl EquationForm {
    /// The style and optional parameter from a saved equation.
    pub fn from_xml(style: &str, parameter: Option<&str>) -> Option<Self> {
        Some(match style {
            "implicit" => Self::Implicit,
            "explicit" => Self::Explicit,
            "general" => Self::General,
            "specific" => Self::Specific,
            "parametric" => Self::Parametric(parameter.unwrap_or("t").to_owned()),
            "user" => Self::User,
            "vertex" => Self::Vertex,
            "conic" => Self::Conic,
            _ => return None,
        })
    }

    /// The style name used in saved files.
    pub fn xml_style(&self) -> &'static str {
        match self {
            Self::Implicit => "implicit",
            Self::Explicit => "explicit",
            Self::General => "general",
            Self::Specific => "specific",
            Self::Parametric(_) => "parametric",
            Self::User => "user",
            Self::Vertex => "vertex",
            Self::Conic => "conic",
        }
    }
}

impl Def {
    pub fn kind(&self) -> Kind {
        match self {
            Def::FreePoint { .. }
            | Def::Midpoint(..)
            | Def::IntersectLines(..)
            | Def::IntersectLineCircle { .. }
            | Def::IntersectCircles { .. } => Kind::Point,
            Def::XAxis
            | Def::YAxis
            | Def::Line(..)
            | Def::Perpendicular { .. }
            | Def::Parallel { .. } => Kind::Line,
            Def::Segment(..) => Kind::Segment,
            Def::CircleThrough { .. } | Def::CircleRadius { .. } => Kind::Circle,
            Def::Number(_) | Def::Distance(..) => Kind::Number,
            Def::Boolean(_) => Kind::Boolean,
            Def::Conditional { kind, .. } => *kind,
            Def::ToolOutput { kind, .. } => *kind,
            Def::Button => Kind::Button,
            Def::InputBox(_) => Kind::InputBox,
            Def::Image(_) => Kind::Image,
            Def::Chart(d) => d.kind(),
            Def::Walk(_) => Kind::List,
            Def::PenStroke => Kind::PenStroke,
            Def::Turtle => Kind::Point,
            Def::Angle(_)
            | Def::Measure(MeasureDef::Angle(..))
            | Def::Polygon(PolygonDef::Angle { .. }) => Kind::Angle,
            Def::AngleObject(d) => d.kind(),
            Def::Lines(d) => d.kind(),
            Def::Conic(d) => d.kind(),
            Def::Measure(d) => d.kind(),
            Def::Transform(d) => d.kind(),
            Def::Vector(d) => d.kind(),
            Def::Predicate(d) => d.kind(),
            Def::Prove(d) => d.kind(),
            Def::Point(d) => d.kind(),
            Def::IntersectConics(d) => d.kind(),
            Def::IntersectLineConic(d) => d.kind(),
            Def::IntersectBoundary(d) => d.kind(),
            Def::Expr(d) => d.kind(),
            Def::Polygon(d) => d.kind(),
            Def::GeneralConic(d) => d.kind(),
            Def::ConicPart(d) => d.kind(),
            Def::Path(d) => d.kind(),
            Def::Arc(d) => d.kind(),
            Def::ImplicitCurve(_) => Kind::ImplicitCurve,
            Def::Equation(d) => {
                if d.is_conic() {
                    Kind::Conic
                } else {
                    Kind::Line
                }
            }
            Def::Locus(d) => d.kind(),
            Def::Optimize(d) => d.kind(),
            Def::Calculus(d) => d.kind(),
            Def::Discrete(_) => Kind::Locus,
            Def::Analysis(d) => d.kind(),
        }
    }

    /// The stored list of parents this definition reads, if it has one.
    pub fn list(&self) -> Option<IdList> {
        match self {
            Def::Image(list) => Some(*list),
            Def::Conditional { args, .. } => Some(*args),
            Def::ToolOutput { inputs, .. } => Some(*inputs),
            Def::Chart(d) => Some(d.args),
            Def::Walk(d) => Some(d.args),
            Def::Polygon(d) => d.list(),
            Def::GeneralConic(d) => d.list(),
            _ => None,
        }
    }

    /// The same definition reading the list `list` instead of its own.
    /// A definition without a list is returned unchanged.
    pub fn with_list(self, list: IdList) -> Def {
        match self {
            Def::Image(_) => Def::Image(list),
            Def::Conditional { kind, .. } => Def::Conditional { args: list, kind },
            Def::ToolOutput {
                kind,
                invocation,
                output,
                ..
            } => Def::ToolOutput {
                kind,
                inputs: list,
                invocation,
                output,
            },
            Def::Chart(mut d) => {
                d.args = list;
                Def::Chart(d)
            }
            Def::Walk(mut d) => {
                d.args = list;
                Def::Walk(d)
            }
            Def::Polygon(d) => Def::Polygon(d.with_list(list)),
            Def::GeneralConic(d) => Def::GeneralConic(d.with_list(list)),
            other => other,
        }
    }

    pub fn is_free(&self) -> bool {
        matches!(
            self,
            Def::FreePoint { .. }
                | Def::Number(_)
                | Def::Boolean(_)
                | Def::Button
                | Def::InputBox(None)
                | Def::Angle(_)
                | Def::Vector(VectorDef::Free { .. })
        ) || matches!(*self, Def::AngleObject(d) if d.is_free())
    }

    /// The value of a free number or a free angle, with an angle style or
    /// without: what can be a slider (`GeoAngle` is a `GeoNumeric`).
    pub fn free_scalar(&self) -> Option<f64> {
        match *self {
            Def::Number(v) | Def::Angle(v) => Some(v),
            Def::AngleObject(AngleDef {
                source: AngleSource::Free(v),
                ..
            }) => Some(v),
            _ => None,
        }
    }

    /// The object whose image this definition is, when a geometric
    /// transform keeps the type of a segment, ray, arc or sector
    /// (`LimitedPath.createTransformedObject`).
    pub(crate) fn transform_source(&self) -> Option<Id> {
        match self {
            Def::Transform(d) => Some(algo::transform::source_of(d)),
            Def::Arc(
                ArcDef::Transform { src, .. }
                | ArcDef::ApplyMatrix { src, .. }
                | ArcDef::TranslatePart { src, .. }
                | ArcDef::InvertPart { src, .. }
                | ArcDef::InvertSegment { src, .. },
            ) => Some(*src),
            Def::Vector(VectorDef::Translate { src, .. }) => Some(*src),
            _ => None,
        }
    }

    /// The objects this definition reads. An expression reads the objects
    /// of its tree, which [`expr::parents`] lists, and an equation those of
    /// its coefficients ([`expr::equation::parents`]).
    pub(crate) fn parents(&self) -> Parents {
        match *self {
            Def::XAxis
            | Def::YAxis
            | Def::FreePoint { .. }
            | Def::Number(_)
            | Def::Boolean(_)
            | Def::Button
            | Def::Conditional { .. }
            | Def::ToolOutput { .. }
            | Def::InputBox(None)
            | Def::Image(_)
            | Def::Chart(_)
            | Def::Walk(_)
            | Def::PenStroke
            | Def::Turtle
            | Def::Angle(_)
            | Def::Expr(_)
            | Def::Equation(_)
            | Def::ImplicitCurve(_) => Parents::none(),
            Def::InputBox(Some(id)) => Parents::of(&[id]),
            Def::Line(p, q)
            | Def::Segment(p, q)
            | Def::Midpoint(p, q)
            | Def::Distance(p, q)
            | Def::IntersectLines(p, q) => Parents::of(&[p, q]),
            Def::Perpendicular { through, to } | Def::Parallel { through, to } => {
                Parents::of(&[through, to])
            }
            Def::CircleThrough { center, through } => Parents::of(&[center, through]),
            Def::CircleRadius { center, radius } => Parents::of(&[center, radius]),
            Def::IntersectLineCircle { line, circle, .. } => Parents::of(&[line, circle]),
            Def::IntersectCircles { c1, c2, .. } => Parents::of(&[c1, c2]),
            Def::IntersectConics(d) => d.parents(),
            Def::IntersectLineConic(d) => d.parents(),
            Def::IntersectBoundary(d) => d.parents(),
            Def::Lines(d) => d.parents(),
            Def::Conic(d) => d.parents(),
            Def::Measure(d) => d.parents(),
            Def::AngleObject(d) => d.parents(),
            Def::Transform(d) => d.parents(),
            Def::Vector(d) => d.parents(),
            Def::Predicate(d) => d.parents(),
            Def::Prove(d) => Parents::of(&[d.statement]),
            Def::Point(d) => d.parents(),
            Def::Polygon(d) => d.parents(),
            Def::GeneralConic(d) => d.parents(),
            Def::ConicPart(d) => d.parents(),
            Def::Path(d) => d.parents(),
            Def::Arc(d) => d.parents(),
            Def::Locus(d) => d.parents(),
            Def::Optimize(d) => d.parents(),
            Def::Calculus(d) => d.parents(),
            Def::Discrete(d) => d.parents(),
            Def::Analysis(d) => d.parents(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    EmptyLabel,
    DuplicateLabel(String),
    UnknownObject,
    WrongKind {
        label: String,
        expected: &'static [Kind],
        found: Kind,
    },
    NotFree(String),
    BadIndex(u8),
    NotFinite,
    InvalidTransformList,
    EvaluationLimit,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::EmptyLabel => write!(f, "object name is empty"),
            Error::DuplicateLabel(l) => write!(f, "object `{l}` already exists"),
            Error::UnknownObject => write!(f, "unknown object"),
            Error::WrongKind {
                label,
                expected,
                found,
            } => {
                let names: Vec<String> = expected.iter().map(|k| k.to_string()).collect();
                write!(
                    f,
                    "`{label}` is a {found}, expected a {}",
                    names.join(" or ")
                )
            }
            Error::NotFree(l) => write!(
                f,
                "`{l}` is a dependent object and cannot be changed directly"
            ),
            Error::BadIndex(i) => write!(f, "intersection index {i} is out of range"),
            Error::NotFinite => write!(f, "coordinates must be finite numbers"),
            Error::EvaluationLimit => {
                write!(f, "expression validation exceeded the evaluation limit")
            }
            Error::InvalidTransformList => write!(
                f,
                "the list transform has no reusable geometry for its first element"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// A state to return to with [`Construction::rollback`].
#[derive(Clone, Debug)]
pub struct Checkpoint {
    len: usize,
    lists: usize,
    exprs: usize,
    frozen_line_starts: usize,
    proof_intersections: usize,
    image_assets: usize,
    step: usize,
    tool_lines: usize,
    look_requests: usize,
    /// How many rollbacks the construction had made when it was taken.
    generation: u64,
    protocol: Option<ProtocolCheckpoint>,
}

#[derive(Clone, Debug)]
struct RigidReplacement {
    polygon: Id,
    point: Id,
    definition: Def,
    path: Option<PathState>,
}

/// Appending a construction element can update earlier protocol dependents.
/// Save the first prior record touched between checkpoints, as part of the
/// actual update. A construction holds a weak reference so these records
/// are released when the last checkpoint is dropped.
type ProtocolHistory = Mutex<Vec<ProtocolFrame>>;

#[derive(Clone, Debug)]
struct ProtocolCheckpoint {
    history: Arc<ProtocolHistory>,
    frame: usize,
    _live: Arc<()>,
}

#[derive(Debug)]
struct ProtocolFrame {
    live: Weak<()>,
    before: BTreeMap<usize, ProtocolRecord>,
}

impl ProtocolFrame {
    fn merge_unused_tail(frames: &mut Vec<Self>) {
        while frames.len() > 1
            && frames
                .last()
                .is_some_and(|frame| frame.live.strong_count() == 0)
        {
            let unused = frames.pop().expect("unused frame");
            let earlier = &mut frames.last_mut().expect("earlier frame").before;
            for (i, record) in unused.before {
                earlier.entry(i).or_insert(record);
            }
        }
    }
}

#[derive(Debug)]
struct ProtocolRecord {
    value: Value,
    fields: ProtocolFields,
}

#[derive(Debug)]
enum ProtocolFields {
    Circle(Option<CircleRecord>),
    Conic(Box<ConicData>),
    Arc(Box<ArcData>),
    Path(PathState),
    Bisector(Option<(f64, f64)>),
    ClosestPath(Option<f64>),
    Vertex,
    ListExpression(ExprDef, Box<expr::ListRecords>),
    InequalityVertex {
        pending: bool,
        history: Option<expr::inequality::Helpers>,
    },
}

enum Propagation<'a> {
    Live,
    SliderTransient,
    Redefinition {
        refresh: DefinitionRefresh,
        rebuild_records: bool,
        refresh_proofs: bool,
    },
    Reload,
    RecordProtocol(&'a mut BTreeMap<usize, ProtocolRecord>),
    RestoreProtocol(&'a [usize]),
    /// `Live`, with a call before each object that tells whether this has
    /// already set it.
    Prepared(PrepareObject<'a>),
}

type PrepareObject<'a> = &'a mut dyn FnMut(&mut Construction, usize, &mut DirtySet) -> bool;

type CircleRecord = (f64, f64, f64);

/// [`Construction::rollback`] refused a checkpoint: the construction was
/// rolled back since it was taken, or it is longer than the construction
/// (it belongs to another one). Nothing was changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleCheckpoint;

impl fmt::Display for StaleCheckpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the checkpoint is stale: the construction was rolled back since it was taken"
        )
    }
}

impl std::error::Error for StaleCheckpoint {}

/// A definition's place in the construction protocol. An output stores
/// its representative's def index, and follows its position when it moves.
#[derive(Clone, Copy)]
enum ProtocolEntry {
    Hidden,
    Element(u32),
    Output(u32),
}

/// The latest entry of a pair is live. Earlier entries retain the state
/// needed when the outputs added after them are rolled back.
#[derive(Clone, Debug)]
struct LineConicOutput {
    owner: usize,
    key: (Id, Id),
    prior: Option<usize>,
    state: LineConicState,
}

#[derive(Clone, Copy)]
struct TangentOutput {
    owner: usize,
    helper: usize,
    state: TangentState,
}

/// The branch history of a line/conic intersection or tangent output.
#[derive(Clone, Copy, Debug)]
pub struct IntersectionState(IntersectionHistory);

/// Slot order of a conic pair or a pair of tangents at a saved construction
/// checkpoint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConicIntersectionOrder(SavedOrder);

#[derive(Clone, Copy, Debug, PartialEq)]
enum SavedOrder {
    Conics(PairDef),
    /// The first line of a pair of tangents.
    Tangents(Value),
    CommonTangent(SavedContact),
}

#[derive(Clone, Copy, Debug)]
enum IntersectionHistory {
    LineConic(LineConicDef, LineConicState),
    Tangent(TangentDef, TangentState),
}

impl IntersectionState {
    /// Whether the states describe the same output of the same operands.
    pub fn same_definition(self, other: Self) -> bool {
        match (self.0, other.0) {
            (IntersectionHistory::LineConic(a, _), IntersectionHistory::LineConic(b, _)) => {
                a.key() == b.key() && a.output == b.output
            }
            (IntersectionHistory::Tangent(a, _), IntersectionHistory::Tangent(b, _)) => {
                a.same_algorithm(b) && a.which == b.which
            }
            _ => false,
        }
    }

    /// Whether both states assign the same geometric branches to the slots.
    pub fn same_branch(self, other: Self) -> bool {
        match (self.0, other.0) {
            (IntersectionHistory::LineConic(_, a), IntersectionHistory::LineConic(_, b)) => {
                a.same_branch(b)
            }
            (IntersectionHistory::Tangent(_, a), IntersectionHistory::Tangent(_, b)) => {
                a.same_branch(b)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
thread_local! {
    static PROTOCOL_CHECKPOINT_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The objects the sweep of armed distribution commands has looked at.
    pub(crate) static ARMED_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts a visit of the sweep of armed distribution commands.
fn armed_visit() {
    #[cfg(test)]
    ARMED_VISITS.with(|visits| visits.set(visits.get() + 1));
}

/// A geometric construction.
#[derive(Default)]
pub struct Construction {
    defs: Vec<Def>,
    values: Vec<Value>,
    /// See [`Construction::redefinition_count`]; an object that kept its
    /// first definition has no entry.
    redefinitions: BTreeMap<Id, u64>,
    function_values: BTreeMap<Id, expr::Entry>,
    pub(crate) cas_symbols: BTreeMap<Id, algo::calculus::CasSymbols>,
    pub(crate) cas_nan:
        BTreeMap<Id, std::collections::VecDeque<(String, algo::calculus::NanCasState)>>,
    labels: Vec<String>,
    output_labels: BTreeMap<Id, output_labels::LateLabel>,
    /// The outputs that still wait at the end of the lines that a replay runs.
    held_outputs: Option<BTreeSet<Id>>,
    labelled_saved_slots: BTreeSet<Id>,
    output_label_changes: output_labels::OutputLabelChanges,
    regular_vertices: BTreeMap<(Id, u32), Id>,
    /// For each object, the objects that read it directly.
    children: Vec<Children>,
    /// Dependencies discovered by parsing a command's current text.
    parsed_inputs: BTreeMap<Id, Vec<Id>>,
    pending_parsed_inputs: BTreeSet<Id>,
    cell_lookups: BTreeMap<Id, Vec<crate::spreadsheet::Address>>,
    cell_lookup_readers: BTreeMap<crate::spreadsheet::Address, BTreeSet<Id>>,
    /// Empty while creation order is also evaluation order.
    evaluation_order: EvaluationOrder,
    // The prover reads labels in the reference's XML construction order.
    proof_order: EvaluationOrder,
    /// For each object, what its rule needs from the definitions of other
    /// objects, decided when it is created (see [`algo::intersect::Hint`]).
    hints: Vec<algo::intersect::Hint>,
    /// Permutations restored from the positions of existing intersections
    /// when the construction is rebuilt by a redefinition.
    intersection_swaps: BTreeSet<(Id, Id)>,
    by_label: HashMap<String, Id>,
    /// The custom tools of the document.
    tools: tools::Tools,
    /// The names of the run of a tool under way.
    tool_scope: Option<Arc<tools::ToolScope>>,
    /// Lines the runs of tools executed.
    tool_lines: usize,
    /// The outputs of the run of a tool that made an object.
    tool_runs: BTreeMap<Id, Arc<[Id]>>,
    tool_instances: tools::Instances,
    /// What shows and colours the outputs of tools.
    tool_looks: BTreeMap<Id, tools::RunLook>,
    spreadsheet_slots: BTreeMap<crate::spreadsheet::Address, Id>,
    blank_cells: BTreeSet<Id>,
    /// Cells typed while they were empty cells: the grid keeps them empty
    /// (`GeoElement.isEmptySpreadsheetCell`), but they are saved and read.
    hidden_cells: BTreeSet<Id>,
    /// Empty cells that show `?` since the construction was built again.
    shown_blank_cells: BTreeSet<Id>,
    cell_inputs: HashMap<Id, String>,
    replacement_target: Option<Id>,
    input_box_replacement: Option<Id>,
    optimizers: Vec<Id>,
    /// The optimizer updating the rest of the construction after its search.
    optimizer_final_update: Option<(Id, u64)>,
    images: image::Images,
    charts: std::collections::BTreeMap<Id, algo::charts::ChartData>,
    /// What the last refused redefinition makes of the parts of a chart.
    redefined_chart: Option<(Id, chart_redefinition::Redefined)>,
    walks: std::collections::BTreeMap<Id, algo::walk::WalkData>,
    /// The conic records the variables of an iteration hold during its
    /// walk, which readers take in place of the element they copy.
    walk_conics: Vec<(Id, ConicData)>,
    proofs: std::collections::BTreeMap<Id, algo::prover::ProofData>,
    proof_intersections: algo::prover::IntersectionTranslations,
    /// The line coefficients a conditional segment took from a selected
    /// line (`GeoSegment.set(GeoLine)` copies the coefficients and keeps the
    /// end points). Kept outside [`Value`] so that it stays 48 bytes; absent
    /// while the coefficients are those of the end points.
    segment_carriers: std::collections::BTreeMap<Id, (f64, f64, f64)>,
    /// The animations of the sliders and of the points on paths, see
    /// [`Construction::animate`].
    animations: std::collections::BTreeMap<Id, animation::Animation>,
    /// Whether the animation timer runs (`AnimationManager.isRunning`); a
    /// playing slider moves only while it does.
    animation_running: bool,
    /// The objects without a label a script command set playing
    /// (`StartAnimation(Point(c))`), see
    /// [`Construction::start_unlabelled_animation`].
    unlabelled_animations: animation::Unlabelled,
    /// The counter of animation starts (see
    /// [`Construction::set_animation_playing`]): the animation started last
    /// steps first.
    animation_serial: u64,
    /// Whether a file is being saved (`Kernel.isSaving`): no frame runs
    /// meanwhile.
    saving: bool,
    /// The sliders that jump to random values (`GeoNumeric.setRandom`).
    random_sliders: std::collections::BTreeSet<Id>,
    /// Arbitrary constants of CAS answers, true if their creating
    /// command has been deleted and a cached answer can still read them.
    arbitrary_constants: std::collections::BTreeMap<Id, bool>,
    /// Saved arbitrary constants no command has taken yet.
    unclaimed_constants: Vec<arbitrary::Unclaimed>,
    /// The numbers random sliders jump to.
    random: animation::JavaRandom,
    /// A full recomputation of the construction's random algorithms.
    full_random_update: bool,
    /// See [`Self::random_update_ran`].
    random_update_ran: bool,
    /// The point a `RandomPointIn` takes at its next computation in place of
    /// a new one (`SetRandomValue`, see `kernel::random`).
    random_points: std::sync::Mutex<std::collections::BTreeMap<Id, (f64, f64)>>,
    /// Where the animation of a point made by `Point(path)` goes on from:
    /// GeoGebra's `GeoPoint.animationValue`, the normalized path parameter
    /// (0 to 1) of its last `setCoords`.
    path_animation_values: std::collections::BTreeMap<Id, f64>,
    /// What commands asked for the look of objects (see
    /// [`Construction::take_look_requests`]).
    look_requests: Vec<(Id, animation::LookRequest)>,
    /// The frozen points of the pen strokes.
    pub(crate) strokes: std::collections::BTreeMap<Id, algo::stroke::StrokeData>,
    pub(crate) attached_stroke_points: usize,
    /// The copies of strokes that the eraser cut, until they are computed
    /// again (see [`Construction::cut_stroke_copy`]).
    pub(crate) cut_strokes: std::collections::BTreeSet<Id>,
    /// The paths of the turtles.
    turtles: turtle::Turtles,
    slider_styles: std::collections::BTreeMap<Id, control::SliderStyle>,
    input_box_styles: std::collections::BTreeMap<Id, control::InputBoxStyle>,
    /// The vectors whose start point no drawing shows yet (see
    /// [`Construction::set_vector_start`]).
    undrawn_starts: BTreeSet<Id>,
    /// The vectors that got a start point since the points on them were
    /// computed (see [`Construction::unmeasured_path`]).
    unmeasured_paths: BTreeSet<Id>,
    /// The vectors that start at a point of the construction or at an
    /// expression, with the start that their readers saw last.
    attached_starts: BTreeMap<Id, Option<Option<(f64, f64)>>>,
    /// [`Construction::follow_start_points`] runs.
    follows_starts: bool,
    /// Input boxes linked once the construction was read
    /// (`processLinkedGeoList`), to the objects they edit.
    late_input_links: BTreeMap<Id, Id>,
    checkbox_styles: std::collections::BTreeMap<Id, control::CheckboxStyle>,
    slider_labels: BTreeMap<Id, control::SliderLabel>,
    number_rounding: control::NumberRounding,
    free_booleans: Vec<Id>,
    appearance_channels: std::collections::BTreeMap<Id, [Option<appearance::Channel>; 4]>,
    /// The channels that have each word, kept from one rename to the next.
    channel_words: Option<HashMap<String, Vec<(Id, usize)>>>,
    appearances: std::collections::BTreeMap<Id, appearance::Appearance>,
    pub(crate) anchor_paths: expr::point_anchor::Placements,
    /// The segments, rays, arcs and sectors that allow intersections
    /// outside themselves (`LimitedPath.allowOutlyingIntersections`).
    outlying_intersections: std::collections::BTreeSet<Id>,
    /// Whether the construction was read from a file, whose objects may have
    /// the label `z` (`Construction.isFileLoading`).
    file_labels: bool,
    /// Whether the lines of that file are being read: an output they list
    /// without a label takes a default one.
    file_slots: bool,
    /// The lines come from a journal, which has the names that the empty
    /// slots of a root command got ([`Self::replay_file_lines`]).
    replayed_slots: bool,
    /// A replay receives the actual output labels from the journal or XML.
    explicit_labels: bool,
    /// Whether a list with all names in quotes makes a command that is not
    /// listed. Only the journal and the program write one: from anybody else
    /// it is an error.
    pub(crate) unseen_names: bool,
    /// Set while a line runs that is new and not replayed (see
    /// [`crate::script::exec_new`]).
    pub(crate) new_line: bool,
    /// The next redefinition only puts other constants into the command of
    /// the object (`AlgoElement.setFrom`): the splines stay as they are.
    pub(crate) sets_constants: bool,
    /// The error of a locus which that line made and the reference refuses.
    pub(crate) refused_locus: Option<String>,
    drawing_styles: std::collections::BTreeMap<Id, DrawingStyle>,
    drawing_layers: u16,
    text_presentations: HashMap<Id, text::TextOverrides>,
    /// Selected equation forms and their display revisions.
    equation_forms: HashMap<Id, (EquationForm, u64)>,
    /// The coordinate style of a point that no definition of it states: a
    /// free point made from a complex number (`A = 1 + 2i`), or one whose
    /// style the properties dialog set. A dependent point takes its style
    /// from what its expression evaluates to, so it has no entry.
    coordinate_styles: HashMap<Id, crate::algo::point::CoordMode>,
    /// The objects in symbolic mode, with what `initSymbolicMode` cached
    /// of a number's definition (see [`crate::expr::symbolic`]).
    pub(crate) symbolic: HashMap<Id, Option<crate::expr::symbolic::Cached>>,
    /// Original expressions whose structure is lost when bound to a value,
    /// and the calls of [`Construction::command_source`], which start with
    /// [`COMMAND_SOURCE`].
    construction_sources: HashMap<Id, String>,
    file_definitions: BTreeMap<Id, Box<str>>,
    definition_source_bytes: usize,
    reserved_definition_source_bytes: usize,
    /// The stored lists of parents, one after the other (see [`IdList`]).
    lists: Vec<Id>,
    /// For each family of generated labels (see [`Construction::label_hint`]),
    /// the first index that may still be free. Behind a mutex because the
    /// label searches only borrow the construction.
    label_hints: std::sync::Mutex<HashMap<String, usize>>,
    // Scratch state for updates, kept to avoid allocating on every drag.
    dirty: DirtySet,
    /// The objects an update left as they were because the `compute` of a
    /// spline threw (see [`Self::spline_fault`]), by index: with the
    /// exception the object whose update it ended (the spline, or a locus
    /// whose samples met it), and what came after that one. The next update
    /// that reaches an object computes it.
    pub(crate) interrupted: BTreeMap<usize, Option<algo::analysis::SplineFault>>,
    /// Whether the next sweep is the `updateCascade` of an edit, which such
    /// an exception ends. The nested passes and the samples of a locus are
    /// not.
    cascade_of_edit: bool,
    /// The exception that ended such a sweep, until a caller asks for it.
    pub(crate) update_exception: Option<algo::analysis::SplineFault>,
    /// Marks of the sweep of armed distribution commands: the objects an
    /// armed command reads, and those on the ways to it. Both are empty
    /// between sweeps.
    sweep_marks: DirtySet,
    sweep_seen: DirtySet,
    /// Trees of the expression objects.
    pub(crate) exprs: expr::Table,
    /// How many times [`Construction::rollback`] has run: a checkpoint taken
    /// before the last rollback is stale. Changed by nothing else.
    generation: u64,
    protocol_history: Mutex<Weak<ProtocolHistory>>,
    /// The conic records of the [`Def::GeneralConic`] objects, with the
    /// index of each object, in creation order.
    conics: Vec<(usize, ConicData)>,
    /// The output permutation and previous positions of conic intersections.
    conic_intersections: Vec<(usize, PairState)>,
    /// Literal circle selectors share one branch history in continuous mode.
    /// The first output owns it until that output is rolled back.
    indexed_circles: BTreeMap<(Id, Id), (usize, Box<PairState>)>,
    /// Raw coordinates of points with a non-unit weight, indexed by object.
    homogeneous_points: BTreeMap<usize, (f64, f64, f64)>,
    /// Directions whose triple has weight one after normalization.
    normalized_directions: BTreeSet<usize>,
    /// A parallel pair hides one bisector without clearing its direction.
    hidden_bisector_normals: BTreeMap<usize, (f64, f64)>,
    /// The last parameter of each closest point on a circle or parametric curve.
    closest_path_parameters: BTreeMap<usize, f64>,
    /// Where the drawable of each text was drawn last (see `place_text`).
    text_boxes: BTreeMap<usize, text::TextBox>,
    text_layout_font: Option<f32>,
    line_conic_outputs: Vec<LineConicOutput>,
    tangent_outputs: Vec<TangentOutput>,
    /// Most recently added output for each pair owns its solver state.
    line_conic_pairs: BTreeMap<(Id, Id), usize>,
    continuous_conic_intersections: bool,
    project_constrained_points: bool,
    // Edges that must send an update even when their source value stays
    // equal, along the input graph of a circle intersected with itself.
    self_circle_updates: BTreeMap<Id, BTreeSet<Id>>,
    self_circle_outputs: Vec<Id>,
    pub(crate) function_roots: algo::intersect::functions::FunctionRootCache,
    pub(crate) inequality_helpers: expr::inequality::VertexHelpers,
    pub(crate) clips: algo::polygon_clip::ClipCache,
    pub(crate) analysis: AnalysisCache,
    last_update_requires_replay: bool,
    saved_transform_reset_slots: usize,
    saved_variable_reset_slots: usize,
    replaced_closest_angles: Vec<Id>,
    changed_closest_angle: bool,
    used_retained_closest_angle: bool,
    /// The states of the points on paths, with the index of each point, in
    /// creation order.
    paths: Vec<(usize, PathState)>,
    /// The last circle written by a circle command whose setter now
    /// returns before writing (see [`algo::circle::keeps_record`]), by
    /// owner. Used by the point optimizer and readers of the conic record.
    circle_records: Vec<(usize, CircleRecord)>,
    rigid_replacements: Vec<RigidReplacement>,
    rigid_removals: Vec<rigid::Removal>,
    /// The persistent intersection of each common tangent with its polar conic.
    common_tangents: Vec<(usize, CommonTangentState)>,
    /// The records of the arcs and sectors, with the index of each object,
    /// in creation order.
    arcs: Vec<(usize, ArcData)>,
    /// Equation records in allocation order. Redefining an earlier object
    /// can append a record with a smaller owner ID. A successful replacement
    /// invalidates older checkpoints. The slot stays reserved for that owner
    /// if it temporarily stops being an equation.
    pub(crate) equations: Vec<(usize, EquationRecord)>,
    pub(crate) implicit_curves: Vec<(usize, expr::equation::implicit::Record)>,
    /// The points of the loci, with the index of each object, in creation
    /// order.
    loci: Vec<(usize, LocusData)>,
    /// The pairs of tangents in the copies that the loci sample.
    locus_copies: BTreeMap<locus::CopyKey, locus::LocusCopy>,
    /// Whether the loci are sampled again without a recalculation of theirs.
    resampling_loci: bool,
    /// The calculus records: the tree or list elements of the calculus
    /// objects that keep one (`algo::calculus`), by owner index.
    calculus: Vec<(usize, CalcRecord)>,
    /// The nodes all calculus records keep, bounded by
    /// `algo::calculus::MAX_RECORD_NODES`.
    calculus_nodes: usize,
    /// The graphics window used to sample loci. A headless construction
    /// uses the reference window.
    locus_view: Option<[f64; 6]>,
    /// The graphics window the view-dependent objects read (`Corner`,
    /// `AxisStepX`, `AxisStepY`); the app keeps it current, a headless
    /// construction uses the reference window.
    view_state: Option<[f64; 6]>,
    /// The graphics window of the construction that this one replays: it is
    /// still shown, whatever window the file has.
    pub(crate) replayed_view: Option<[f64; 6]>,
    /// The window for the next replay, if it is not the shown one.
    replay_window: Option<[f64; 6]>,
    pub(crate) grid_spacing: algo::measure::GridSpacing,
    /// Dimensions of the application window in logical pixels for Corner(6).
    window_size: [u32; 2],
    /// The windows of a document with a second graphics view.
    second_view: views::SecondView,
    /// Definitions that read the graphics window, in creation order.
    view_readers: Vec<usize>,
    /// The number of construction elements through the current step.
    step: usize,
    /// The def indices of the construction elements (`ceList`) in protocol
    /// order. A polygon and its sides share one construction element.
    elements: Vec<u32>,
    /// Membership in `elements` for each def.
    element_of: Vec<ProtocolEntry>,
    /// The indices of the objects that read the construction step, so that
    /// adding an object or `SetConstructionStep` can recompute them.
    protocol: Vec<usize>,
    /// Line starts installed by the path mover, with their insertion order
    /// so a rollback can remove starts added to pre-existing lines. The
    /// `Option<Id>` is the locus that installed the start, so a rebuild that
    /// drops the locus knows which starts it has to place itself; a start a
    /// rebuild installed carries no locus.
    pub(crate) frozen_line_starts: HashMap<Id, (f64, f64, usize, Option<Id>)>,
    pub(crate) list_paths: ListPaths,
    /// The intervals of the free numbers made by `Slider`, with the index of
    /// each number, in creation order.
    sliders: Vec<(usize, f64, f64)>,
    saved_slider_bounds: HashMap<Id, [Option<slider::Bound>; 2]>,
    slider_default_slots: BTreeMap<Id, usize>,
    slider_updates: Vec<Id>,
    /// How deep the nested cascades of sliders clamped by an endpoint that
    /// reads them run (`GeoNumeric.resolveMinMax` calling `updateCascade`).
    passive_slider_depth: u8,
    slider_animation_options: HashMap<Id, slider::SliderOptions>,
    // Anonymous arguments of a replaced Slider can keep a root in
    // use, even after its step was copied by value. These extra uses
    // end when the construction is read again (including undo).
    transient_slider_inputs: BTreeSet<Id>,
    // A speed loaded with a missing interval root keeps the point
    // but receives no cascade from that slot until a fresh XML read.
    // The same holds for an object of the file that reads such a point
    // (`read_late_root_readers`): the pair is the point and its reader.
    inactive_speed_inputs: BTreeSet<(Id, Id)>,
    // Interval roots that the last XML read left without a root while
    // only sliders read them: the reference lists such a point twice
    // until the next read (`Construction::is_twice_listed_root`).
    twice_listed_roots: BTreeSet<Id>,
    // Detached private speed expressions still occupy their journal
    // positions, but no longer hold a root label after an XML snapshot.
    retired_speed_readers: BTreeSet<Id>,
    controls: Vec<(Id, control::Control)>,
    pub(crate) object_scripts: HashMap<String, Vec<control::ControlScript>>,
}

// Small adjacency lists are cheap to iterate and append to. Large families
// use a tree so moving a child to another parent costs logarithmic work.
#[derive(Clone, Debug, PartialEq)]
enum Children {
    Small(Vec<Id>),
    Large(BTreeSet<Id>),
}

impl Default for Children {
    fn default() -> Self {
        Self::Small(Vec::new())
    }
}

impl Children {
    fn iter(&self) -> impl DoubleEndedIterator<Item = Id> + '_ {
        let (small, large) = match self {
            Self::Small(ids) => (ids.as_slice(), None),
            Self::Large(ids) => (&[][..], Some(ids.iter())),
        };
        small.iter().chain(large.into_iter().flatten()).copied()
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn len(&self) -> usize {
        match self {
            Self::Small(ids) => ids.len(),
            Self::Large(ids) => ids.len(),
        }
    }

    fn insert(&mut self, id: Id) {
        const SMALL_LIMIT: usize = 64;
        match self {
            Self::Small(ids) => {
                if ids.last().is_none_or(|&last| last < id) {
                    ids.push(id);
                } else if let Err(slot) = ids.binary_search(&id) {
                    ids.insert(slot, id);
                }
                if ids.len() > SMALL_LIMIT {
                    *self = Self::Large(ids.iter().copied().collect());
                }
            }
            Self::Large(ids) => {
                ids.insert(id);
            }
        }
    }

    fn remove(&mut self, id: Id) {
        match self {
            Self::Small(ids) => {
                if let Ok(slot) = ids.binary_search(&id) {
                    ids.remove(slot);
                }
            }
            Self::Large(ids) => {
                ids.remove(&id);
            }
        }
    }
}

#[derive(Default)]
struct EvaluationOrder {
    ids: Vec<usize>,
    ranks: Vec<usize>,
}

struct ReplacementOrder {
    evaluation: Option<EvaluationOrder>,
    proof: EvaluationOrder,
}

const MAX_REDEFINITION_EDGES: usize = 1_000_000;

impl EvaluationOrder {
    /// Extends an installed order to `len` objects: every object past its
    /// end keeps the rank of its index, which is what a missing entry
    /// already means to `evaluation_rank` and `proof_rank`. An empty order
    /// is the identity and stays empty.
    ///
    /// A redefinition stages its order for the objects before the staged
    /// one, and may append hidden objects (the literal boolean of each
    /// detached slider end) before installing it. Appending to such a
    /// short order would file the next object under the rank slot of an
    /// older one, so the order stops being a permutation and a later
    /// reorder counts one edge twice and reports a cycle that is not there.
    fn cover(&mut self, len: usize) {
        if self.ids.is_empty() {
            return;
        }
        for i in self.ids.len()..len {
            self.ids.push(i);
        }
        for i in self.ranks.len()..len {
            self.ranks.push(i);
        }
    }

    fn discard_since(&mut self, len: usize) {
        if self
            .ids
            .get(len..)
            .is_some_and(|tail| tail.iter().any(|&id| id < len))
        {
            self.ids.retain(|&id| id < len);
            for (rank, &id) in self.ids.iter().enumerate() {
                self.ranks[id] = rank;
            }
        } else {
            self.ids.truncate(len);
        }
        self.ranks.truncate(len);
    }
}

enum DefinitionRefresh {
    All,
    Selected(DirtySet),
}

/// The objects waiting to be recomputed during an update; empty between
/// updates. `levels[0]` has one bit per object. Each further level has one
/// bit per word of the level below, set whenever that word is not zero, and
/// the last level is a single word. Bits above level 0 are cleared lazily:
/// one may stay set for a word that has become zero, until a search meets
/// it. Finding the next dirty object then costs a few reads per level
/// however far away it is, and a drag with few dirty objects touches little
/// more than level 0.
#[derive(Clone, Default)]
pub(crate) struct DirtySet {
    levels: Vec<Vec<u64>>,
    /// How many objects are in the set.
    len: usize,
}

impl DirtySet {
    /// Makes room for `n` objects. A construction only grows, and level 0 is
    /// zero between updates, so new words are clean; when a level has to be
    /// added the upper levels start over from zero.
    fn fit(&mut self, n: usize) {
        let words = n.div_ceil(64).max(1);
        if self.levels.first().map_or(0, Vec::len) == words {
            return;
        }
        let mut sizes = vec![words];
        while sizes[sizes.len() - 1] > 1 {
            sizes.push(sizes[sizes.len() - 1].div_ceil(64));
        }
        if sizes.len() == self.levels.len() {
            for (level, size) in self.levels.iter_mut().zip(sizes) {
                level.resize(size, 0);
            }
        } else {
            self.levels = sizes.into_iter().map(|size| vec![0; size]).collect();
        }
    }

    fn contains(&self, i: usize) -> bool {
        self.levels[0][i / 64] & (1 << (i % 64)) != 0
    }

    fn insert(&mut self, i: usize) {
        let word = &mut self.levels[0][i / 64];
        let bit = 1 << (i % 64);
        if *word & bit != 0 {
            return;
        }
        let was = *word;
        *word |= bit;
        self.len += 1;
        if was != 0 {
            // the levels above already mark this word
            return;
        }
        let mut pos = i / 64;
        for level in &mut self.levels[1..] {
            let word = &mut level[pos / 64];
            let was = *word;
            *word |= 1 << (pos % 64);
            if was != 0 {
                break;
            }
            pos /= 64;
        }
    }

    /// Removes `i`. The levels above keep their marks; the next search
    /// meets and clears them.
    fn remove(&mut self, i: usize) {
        let word = &mut self.levels[0][i / 64];
        let bit = 1 << (i % 64);
        if *word & bit != 0 {
            *word &= !bit;
            self.len -= 1;
        }
    }

    /// Removes and returns the smallest index in the set, given that none
    /// is below `from`.
    fn pop_first(&mut self, from: usize) -> Option<usize> {
        if self.len == 0 {
            return None;
        }
        // `pos` is a position at `level`. A dirty object at or after `from`
        // exists and is marked on every level, so the search ends before it
        // runs past the end of a level.
        let mut level = 0;
        let mut pos = from;
        loop {
            let bits = self.levels[level][pos / 64] & (u64::MAX << (pos % 64));
            if bits == 0 {
                // nothing more in this word: go on from the next word
                level += 1;
                pos = pos / 64 + 1;
                continue;
            }
            pos = pos / 64 * 64 + bits.trailing_zeros() as usize;
            if level == 0 {
                break;
            }
            if self.levels[level - 1][pos] == 0 {
                // a stale mark: clear it and look further on this level
                self.levels[level][pos / 64] &= !(1 << (pos % 64));
                continue;
            }
            level -= 1;
            pos *= 64;
        }
        self.levels[0][pos / 64] &= !(1 << (pos % 64));
        self.len -= 1;
        Some(pos)
    }
}

/// Display properties stored outside the construction's fixed-size values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawingStyle {
    pub layer: u8,
    pub show_label: bool,
    /// An edit should override the label flag of the original file.
    pub label_edited: bool,
    pub line_thickness: i32,
    pub color: Option<[u8; 3]>,
    /// A saved sector with no opacity or fill pattern has no interior hit.
    pub sector_outline_only: bool,
}

impl DrawingStyle {
    /// Standard stroke thickness for objects drawn in the graphics view.
    pub const GRAPHICS_THICKNESS: i32 = 5;
}

impl Default for DrawingStyle {
    fn default() -> Self {
        Self {
            layer: 0,
            show_label: true,
            label_edited: false,
            line_thickness: 3,
            color: None,
            sector_outline_only: false,
        }
    }
}

fn redefinable(def: Def) -> bool {
    matches!(
        def,
        Def::Number(_)
            | Def::Boolean(_)
            | Def::Angle(_)
            | Def::FreePoint { .. }
            | Def::Turtle
            | Def::Vector(VectorDef::Free { .. })
            | Def::Expr(_)
            | Def::ToolOutput { .. }
            | Def::Measure(MeasureDef::Slope(_))
            | Def::Analysis(AnalysisDef::Curvature {
                output: crate::algo::analysis::CurvatureKind::Scalar
                    | crate::algo::analysis::CurvatureKind::Vector,
                ..
            })
            | Def::Path(
                PathDef::On { .. } | PathDef::OnParam { .. } | PathDef::FixedEndpoint { .. }
            )
            | Def::Point(PointDef::Closest { .. })
    )
}

/// `A_12` as `A_{12}` and back.
pub fn brace_twin(label: &str) -> Option<String> {
    let (base, subscript) = label.rsplit_once('_')?;
    let braced = subscript
        .strip_prefix('{')
        .and_then(|index| index.strip_suffix('}'));
    let index = braced.unwrap_or(subscript);
    if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(match braced {
        Some(_) => format!("{base}_{index}"),
        None => format!("{base}_{{{index}}}"),
    })
}

impl Construction {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.defs.len()
    }

    pub(crate) fn definition_revision(&self) -> u64 {
        self.generation
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// All objects in creation order, excluding the built-in axes.
    pub fn ids(&self) -> impl Iterator<Item = Id> {
        self.ids_from(0)
    }

    /// Objects appended from a storage index, in creation order.
    pub fn ids_from(&self, from: usize) -> impl Iterator<Item = Id> {
        (from..self.defs.len()).map(Id)
    }

    pub fn id(&self, label: &str) -> Option<Id> {
        if let Some(scope) = &self.tool_scope {
            return self.scoped_id(scope, label);
        }
        self.by_label
            .get(label)
            .copied()
            .or_else(|| axis::lookup(label))
    }

    pub(crate) fn spreadsheet_slots(
        &self,
    ) -> impl Iterator<Item = (crate::spreadsheet::Address, Id)> + '_ {
        self.spreadsheet_slots
            .iter()
            .map(|(&address, &id)| (address, id))
    }

    pub(crate) fn spreadsheet_slot(&self, address: crate::spreadsheet::Address) -> Option<Id> {
        if self.tool_scope.is_some() {
            return self.id(&address.label());
        }
        self.spreadsheet_slots
            .get(&address)
            .copied()
            .filter(|id| Some(*id) != self.replacement_target)
    }

    pub fn is_blank_cell(&self, id: Id) -> bool {
        self.blank_cells.contains(&id)
    }

    pub fn spreadsheet_editor_input(&self, id: Id) -> Option<&str> {
        self.cell_inputs.get(&id).map(String::as_str)
    }

    pub(crate) fn remember_cell_input(&mut self, id: Id, input: &str) {
        self.cell_inputs.insert(id, input.to_owned());
    }

    pub(crate) fn add_blank_cell(&mut self, label: &str) -> Result<(), String> {
        let id = self
            .add(label, Def::Number(0.0))
            .map_err(|error| error.to_string())?;
        // `createSpreadsheetGeoElement`: the cell is undefined, not zero
        self.defs[id.0] = Def::Number(f64::NAN);
        self.values[id.0] = Value::Undefined;
        self.blank_cells.insert(id);
        self.request_hidden(id);
        self.request_look(id, animation::LookRequest::Auxiliary);
        Ok(())
    }

    pub fn is_hidden_cell(&self, id: Id) -> bool {
        self.hidden_cells.contains(&id)
    }

    pub fn set_hidden_cell(&mut self, id: Id, hidden: bool) {
        if hidden {
            self.hidden_cells.insert(id);
        } else {
            self.hidden_cells.remove(&id);
        }
    }

    /// An empty cell that an expression names: the reference made it with
    /// `createSpreadsheetGeoElement`. A cell kept only for a range or a
    /// `Cell` lookup does not exist there.
    ///
    /// The equation of a line or conic names its cells the same way: the
    /// copy `A3: x^2 + y^2 = B2` of `CmdFillCells` (`RelativeCopy`
    /// evaluates the shifted definition through `AlgebraProcessor`) finds
    /// `B2` with `lookupLabel` and `autoCreate`, so `B2` is an object of
    /// the construction that the file saves, also with the value a later
    /// `SetValue(B2, 1)` sets in place. The kernel keeps the text of such
    /// an equation as the line of its cell and not as a construction
    /// source, so it is read from there.
    pub fn is_named_blank_cell(&self, id: Id) -> bool {
        let label = self.label(id);
        self.is_blank_cell(id)
            && self.children(id).any(|child| {
                let names = |source: &str| crate::spreadsheet::names_cell(source, label);
                self.construction_source(child).is_some_and(names)
                    || self.equation_names_cell(child, label)
                    || self
                        .spreadsheet_editor_input(child)
                        .and_then(|input| input.trim().strip_prefix('='))
                        .is_some_and(names)
            })
    }

    /// The empty-cell flags go when the reference builds the construction
    /// again (undo, redo, reopening, `Construction.replace`): the flag is
    /// not saved, and the cells show their values.
    pub fn forget_blank_cells(&mut self) {
        self.hidden_cells.clear();
        let named: Vec<Id> = self
            .blank_cells
            .iter()
            .copied()
            .filter(|&id| self.is_named_blank_cell(id))
            .collect();
        self.shown_blank_cells.extend(named);
    }

    /// Whether the grid shows the cell: an empty cell does not until the
    /// construction is built again, nor does a cell typed while empty.
    pub fn is_shown_cell(&self, id: Id) -> bool {
        !self.hidden_cells.contains(&id)
            && (!self.blank_cells.contains(&id) || self.shown_blank_cells.contains(&id))
    }

    pub(crate) fn write_spreadsheet_cell(
        &mut self,
        label: &str,
        blank: bool,
        define: impl FnOnce(&mut Self) -> Result<Option<Id>, String>,
    ) -> Result<Option<Id>, String> {
        let Some(id) = self.id(label) else {
            return define(self);
        };
        let was_blank = self.blank_cells.remove(&id);
        let was_shown = self.shown_blank_cells.remove(&id);
        if blank {
            self.blank_cells.insert(id);
        }
        let result = self.redefine(id, false, define);
        if result.is_ok() {
            self.cell_inputs.remove(&id);
        } else {
            if was_blank {
                self.blank_cells.insert(id);
            } else {
                self.blank_cells.remove(&id);
            }
            if was_shown {
                self.shown_blank_cells.insert(id);
            }
        }
        result
    }

    pub(crate) fn clear_spreadsheet_cell(&mut self, label: &str) -> Result<(), String> {
        if self.id(label).is_some_and(|id| !self.is_blank_cell(id)) {
            self.write_spreadsheet_cell(label, true, |c| {
                expr::define(c, label, "?", false).map(Some)
            })?;
        }
        Ok(())
    }

    pub(crate) fn is_flexible_cell_dependency(&self, child: Id, parent: Id) -> bool {
        matches!(self.def(child), Def::Expr(def) if expr::flexible_cell_dependency(
            self, def, parent, self.is_late_cell_input(child, parent)
        ))
    }

    pub(crate) fn check_spreadsheet_replacement(&self, old: Id, new: Id) -> Result<(), String> {
        let refuse = |reason| format!("object `{}` already exists: {reason}", self.label(old));
        let (before, after) = (self.def(old), self.def(new));
        let same_line = before == after && matches!(before, Def::Line(..));
        if !(same_line || redefinable(before) && redefinable(after)) {
            return Err(refuse("this definition cannot be replaced in place"));
        }
        if self.kind(old) != self.kind(new)
            && self
                .children(old)
                .any(|child| !self.is_flexible_cell_dependency(child, old))
        {
            return Err(refuse("a dependent object requires the original cell kind"));
        }
        Ok(())
    }

    /// Resolves an exact label first, then its alternate subscript spelling.
    pub fn resolve_label(&self, label: &str) -> Option<Id> {
        self.id(label).or_else(|| self.id(&brace_twin(label)?))
    }

    pub(crate) fn definition_owner(&self, label: &str) -> Option<Id> {
        if self.explicit_labels {
            self.id(label)
        } else {
            self.resolve_label(label)
        }
    }

    pub fn with_explicit_labels<T>(&mut self, define: impl FnOnce(&mut Self) -> T) -> T {
        let previous = std::mem::replace(&mut self.explicit_labels, true);
        let result = define(self);
        self.explicit_labels = previous;
        result
    }

    pub fn with_unseen_names<T>(
        &mut self,
        allowed: bool,
        define: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = std::mem::replace(&mut self.unseen_names, allowed);
        let result = define(self);
        self.unseen_names = previous;
        result
    }

    pub fn label(&self, id: Id) -> &str {
        self.labels
            .get(id.0)
            .map_or_else(|| axis::get(id).expect("object id").label, String::as_str)
    }

    pub fn def(&self, id: Id) -> Def {
        let def = self
            .defs
            .get(id.0)
            .copied()
            .unwrap_or_else(|| axis::get(id).expect("object id").def);
        match def {
            Def::IntersectConics(d) => {
                let slot = self
                    .conic_intersection_slot(id.0)
                    .expect("conic intersection state");
                Def::IntersectConics(d.with_state(&self.conic_intersections[slot].1))
            }
            Def::IntersectLineConic(d) => {
                let slot = self.line_conic_slot(id.0).expect("line/conic output");
                let mut state = self.line_conic_outputs[self.line_conic_pairs[&d.key()]].state;
                state.set_nearest(self.line_conic_outputs[slot].state.nearest());
                Def::IntersectLineConic(d.with_state(&state))
            }
            Def::Lines(LineDef::CommonTangent(d)) => {
                self.common_tangent_slot(id.0).map_or(def, |slot| {
                    Def::Lines(LineDef::CommonTangent(
                        d.with_state(&self.common_tangents[slot].1),
                    ))
                })
            }
            _ => def,
        }
    }

    pub fn kind(&self, id: Id) -> Kind {
        match self.def(id) {
            Def::ImplicitCurve(index) => self.implicit_curves[index as usize].1.kind,
            Def::Expr(def) if def.kind() == Kind::Conic => expr::indexed_conic_kind(self, def),
            def => def.kind(),
        }
    }

    /// Whether `id` names an object of this construction, an axis included.
    /// An id of a deleted object (the construction shrank, or a rebuild
    /// renumbered everything after it) is not one, and the accessors above
    /// panic on it.
    pub fn exists(&self, id: Id) -> bool {
        self.labels
            .get(id.0)
            .is_some_and(|label| !rigid::removed_label(label))
            || axis::get(id).is_some()
    }

    pub fn value(&self, id: Id) -> Value {
        self.value_slot(id).cartesian()
    }

    fn value_slot(&self, id: Id) -> Value {
        self.values
            .get(id.0)
            .copied()
            .unwrap_or_else(|| axis::get(id).expect("object id").value)
    }

    /// The selected equation form, or the explicit default of a fit and of
    /// a tangent to a function or a curve (`KernelCAS.tangent`,
    /// `CmdTangent`: `setToExplicitForm`).
    pub fn equation_form(&self, id: Id) -> Option<&EquationForm> {
        self.equation_forms
            .get(&id)
            .map(|(form, _)| form)
            .or_else(|| {
                matches!(
                    self.defs.get(id.0),
                    Some(Def::Lines(
                        LineDef::Fit { .. }
                            | LineDef::TangentFunctionNumber { .. }
                            | LineDef::TangentFunctionPoint { .. }
                            | LineDef::TangentCurvePoint { .. }
                    ))
                )
                .then_some(&EquationForm::Explicit)
            })
    }

    /// A cache key for the equation's display state within this construction.
    pub fn equation_display_revision(&self, id: Id) -> Option<u64> {
        self.equation_forms.get(&id).map(|(_, revision)| *revision)
    }

    /// Changes the display form and refreshes texts that read it.
    pub fn set_equation_form(&mut self, id: Id, form: EquationForm) -> Result<usize, Error> {
        const EQUATIONS: &[Kind] = &[
            Kind::Line,
            Kind::Ray,
            Kind::Circle,
            Kind::Conic,
            Kind::Arc,
            Kind::Sector,
            Kind::ImplicitCurve,
        ];
        let kind = self.defs.get(id.0).ok_or(Error::UnknownObject)?.kind();
        if !EQUATIONS.contains(&kind) {
            return Err(Error::WrongKind {
                label: self.label(id).to_owned(),
                expected: EQUATIONS,
                found: kind,
            });
        }
        let revision = match self.equation_forms.get(&id) {
            Some((previous, _)) if *previous == form => return Ok(0),
            Some((_, revision)) => revision.wrapping_add(1),
            None => 0,
        };
        self.equation_forms.insert(id, (form, revision));
        if self.children[id.0].is_empty() {
            return Ok(0);
        }
        Ok(self.propagate(id))
    }

    /// Includes homogeneous coordinates so algorithms that read the raw
    /// fields see scale changes even when the Cartesian value is unchanged.
    pub fn stored_value(&self, id: Id) -> Value {
        if let Some(&(x, y, z)) = self.homogeneous_points.get(&id.0) {
            return if self.normalized_directions.contains(&id.0) {
                Value::NormalizedPointAtInfinity { x, y }
            } else {
                Value::HomogeneousPoint { x, y, z }
            };
        }
        self.value_slot(id)
    }

    /// The stored homogeneous coordinates of a projective point at infinity.
    pub fn point_at_infinity(&self, id: Id) -> Option<(f64, f64, f64)> {
        let &(x, y, z) = self.homogeneous_points.get(&id.0)?;
        (point_at_infinity(x, y, z) || self.normalized_directions.contains(&id.0))
            .then_some((x, y, z))
    }

    fn store_point_coordinates(&mut self, i: usize, value: Value) -> Value {
        self.normalized_directions.remove(&i);
        match value {
            Value::HomogeneousPoint { x, y, z } => {
                self.homogeneous_points.insert(i, (x, y, z));
                value.cartesian()
            }
            Value::NormalizedPointAtInfinity { x, y } => {
                self.homogeneous_points.insert(i, (x, y, 1.0));
                self.normalized_directions.insert(i);
                Value::Undefined
            }
            _ => {
                self.homogeneous_points.remove(&i);
                value
            }
        }
    }

    /// The coordinate style a point or vector prints in: what `ToComplex`,
    /// `ToPolar` and `ToPoint` set, the style of the points of `ComplexRoot`
    /// and of a complex `Product`; otherwise what the object was given when
    /// it was defined, as the properties dialog and a saved file change it
    /// (`Kernel.COORD_*`). `None` for the Cartesian style and for any other
    /// kind of object.
    pub fn coordinate_mode(&self, id: Id) -> Option<crate::algo::point::CoordMode> {
        use crate::algo::point::CoordMode;
        match self.def(id) {
            Def::Point(PointDef::Convert { mode, .. })
            | Def::Vector(VectorDef::Convert { mode, .. }) => Some(mode),
            // `Product` of points over a range multiplies them as complex
            // numbers and shows the result as one (`AlgoFoldExpression`)
            Def::Expr(d) if expr::is_coordinate_product(self, d) => Some(CoordMode::Complex),
            // the points of `ComplexRoot` are complex numbers
            Def::Analysis(AnalysisDef::Root { input, .. }) if input.is_complex() => {
                Some(CoordMode::Complex)
            }
            _ => self.coordinate_styles.get(&id).copied(),
        }
    }

    /// Whether [`Construction::set_coordinate_style`] takes the object: a
    /// point or a vector whose style does not follow its definition.
    pub fn takes_coordinate_style(&self, id: Id) -> bool {
        matches!(self.kind(id), Kind::Point | Kind::Vector) && !self.coordinate_mode_is_fixed(id)
    }

    /// Whether the coordinate style follows the definition of the object,
    /// so that another one would not last.
    fn coordinate_mode_is_fixed(&self, id: Id) -> bool {
        match self.def(id) {
            Def::Point(PointDef::Convert { .. }) | Def::Vector(VectorDef::Convert { .. }) => true,
            Def::Expr(d) => expr::is_coordinate_product(self, d),
            Def::Analysis(AnalysisDef::Root { input, .. }) => input.is_complex(),
            _ => false,
        }
    }

    /// Sets the coordinate style a point or a vector prints in, as the
    /// properties dialog and a saved file do (`GeoPoint.setMode`), and
    /// updates the objects that read it. A dependent one keeps the style it
    /// is given here through every update; the style of a conversion
    /// (`ToComplex` and the like) follows its definition.
    pub fn set_coordinate_style(
        &mut self,
        id: Id,
        mode: crate::algo::point::CoordMode,
    ) -> Result<usize, Error> {
        use crate::algo::point::CoordMode;
        if !self.takes_coordinate_style(id) {
            return Err(Error::NotFree(self.label(id).to_owned()));
        }
        let style = (mode != CoordMode::Cartesian).then_some(mode);
        if self.coordinate_styles.get(&id).copied() == style {
            return Ok(0);
        }
        let was_complex = self.coordinate_mode(id) == Some(CoordMode::Complex);
        if let Some(mode) = style {
            self.coordinate_styles.insert(id, mode);
        } else {
            self.coordinate_styles.remove(&id);
        }
        if self.children[id.0].is_empty() {
            return Ok(0);
        }
        if was_complex != (mode == CoordMode::Complex) {
            self.retype_readers(id, false);
        }
        Ok(self.propagate(id))
    }

    fn retype_readers(&mut self, id: Id, read_scalars: bool) {
        if self.children[id.0].is_empty() {
            return;
        }
        let mut seen = vec![false; self.len()];
        seen[id.0] = true;
        let mut readers = vec![id];
        let mut next = 0;
        while let Some(&reader) = readers.get(next) {
            next += 1;
            for child in self.children[reader.0].iter() {
                if !std::mem::replace(&mut seen[child.0], true) {
                    readers.push(child);
                }
            }
        }
        readers.sort_unstable_by_key(|&reader| self.evaluation_rank(reader));
        readers.retain(|&reader| reader != id);
        for reader in readers {
            expr::retype(self, std::slice::from_ref(&reader));
            if read_scalars {
                if let Def::Expr(d) = self.def(reader) {
                    self.defs[reader.0] = Def::Expr(expr::scalar_after_read(self, d));
                }
            }
        }
    }

    /// Gives the point `id` the style `COORD_COMPLEX`, as a definition
    /// that evaluates to a complex number does (`AlgebraProcessor`): the
    /// point is new and nothing reads it yet.
    pub(crate) fn set_complex_style(&mut self, id: Id) {
        self.set_created_style(id, crate::algo::point::CoordMode::Complex);
    }

    /// The same for the style `COORD_POLAR` of a polar pair.
    pub(crate) fn set_polar_style(&mut self, id: Id) {
        self.set_created_style(id, crate::algo::point::CoordMode::Polar);
    }

    fn set_created_style(&mut self, id: Id, mode: crate::algo::point::CoordMode) {
        self.coordinate_styles.insert(id, mode);
    }

    /// A point or vector defined by an expression takes the coordinate
    /// style of what the expression evaluates to now (`AlgoDependentPoint`
    /// is made with it): a complex value makes it a complex number, the
    /// value of a polar pair a polar point. An object that replaces another
    /// one keeps the style of that one.
    pub(crate) fn defined_coordinate_style(&mut self, id: Id) {
        if self.replacement_target.is_some() {
            return;
        }
        let Def::Expr(d) = self.def(id) else {
            return;
        };
        if !matches!(d.kind(), Kind::Point | Kind::Vector) {
            return;
        }
        if matches!(expr::raw(self, d), expr::Raw::Complex(..)) {
            self.set_complex_style(id);
        } else if expr::polar_value(self, d) {
            self.set_polar_style(id);
        }
    }

    /// The interval of an angle, including an unbounded numeric angle.
    pub fn angle_style(&self, id: Id) -> Option<AngleStyle> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.angle_style(output);
        }
        match *self.defs.get(id.0)? {
            Def::AngleObject(d) if d.kind() == Kind::Angle => Some(d.style),
            Def::Angle(_) => Some(AngleStyle::Unbounded),
            Def::Expr(d) if d.kind() == Kind::Angle => Some(d.angle_style),
            Def::Measure(MeasureDef::Angle(..)) | Def::Polygon(PolygonDef::Angle { .. }) => {
                Some(AngleStyle::Anticlockwise)
            }
            _ => None,
        }
    }

    fn angle_source(&self, id: Id) -> Option<AngleSource> {
        match *self.defs.get(id.0)? {
            Def::Angle(v) => Some(AngleSource::Free(v)),
            Def::AngleObject(d) if d.kind() == Kind::Angle => Some(d.source),
            Def::Measure(MeasureDef::Angle(a, b, d)) => Some(AngleSource::Points(a, b, d)),
            Def::Polygon(PolygonDef::Angle { poly, k, internal }) => Some(AngleSource::Polygon {
                poly,
                index: k,
                interior: internal,
            }),
            _ => None,
        }
    }

    /// The raw sweep a free angle saves before applying any reflex reflection.
    pub fn free_angle_raw(&self, id: Id) -> Option<f64> {
        let AngleSource::Free(raw) = self.angle_source(id)? else {
            return None;
        };
        Some(if self.angle_style(id) == Some(AngleStyle::Unbounded) {
            raw
        } else {
            AngleStyle::Anticlockwise.value(raw)
        })
    }

    /// The drawable sector of an angle with a finite vertex and nonzero sweep.
    pub fn angle_geometry(&self, id: Id) -> Option<AngleGeometry> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.angle_geometry(output);
        }
        let source = self.angle_source(id)?;
        source.drawing(self, self.number(id)?, self.angle_style(id)?)
    }

    pub(crate) fn list_angle_geometry(&self, id: Id) -> Option<AngleGeometry> {
        let source = self.angle_source(id)?;
        let style = AngleStyle::Anticlockwise;
        source.drawing(self, style.value(source.raw(self)?), style)
    }

    /// Change an angle's interval and update objects that
    /// use it. Its source and raw sweep are preserved.
    pub fn set_angle_style(&mut self, id: Id, style: AngleStyle) -> Result<usize, Error> {
        let old = self.angle_style(id).ok_or(Error::UnknownObject)?;
        if old == style {
            return Ok(0);
        }
        if let Def::Expr(mut d) = self.def(id) {
            d.angle_style = style;
            self.defs[id.0] = Def::Expr(d);
            self.values[id.0] = expr::value(d, expr::raw(self, d));
            return Ok(self.propagate(id));
        }
        let source = self
            .angle_source(id)
            .ok_or_else(|| Error::NotFree(self.label(id).to_owned()))?;
        if style == AngleStyle::Unbounded && source.has_geometry() {
            return Err(Error::NotFree(self.label(id).to_owned()));
        }
        let def = Def::AngleObject(AngleDef { source, style });
        self.defs[id.0] = def;
        self.values[id.0] = self.compute(def, id.0);
        Ok(self.propagate(id))
    }

    /// Whether intersections with this segment, ray, arc or sector may lie
    /// outside it (`LimitedPath.allowOutlyingIntersections`). Off for every
    /// other kind.
    /// Lets the objects of a file keep the label `z`, which an input line
    /// cannot give (the reference reads files with `isFileLoading`).
    pub fn set_file_labels(&mut self, on: bool) {
        self.file_labels = on;
        self.file_slots = on;
        self.replayed_slots = !on;
    }

    /// The lines of the file run again: the points of a root command without
    /// a name in its line have none.
    pub fn replay_file_lines(&mut self) {
        self.replayed_slots = true;
    }

    /// Whether a point of a root command that the file does not name takes
    /// the next default name.
    pub(crate) fn names_root_slots(&self) -> bool {
        self.file_slots && !self.replayed_slots
    }

    /// The file ends here. An output that a later line lists without a label
    /// waits for the one its command gives it.
    pub fn end_file_slots(&mut self) {
        self.file_slots = false;
    }

    pub(crate) fn file_slots(&self) -> bool {
        self.file_slots
    }

    /// Whether [`Self::set_file_labels`] is on.
    pub fn file_labels(&self) -> bool {
        self.file_labels
    }

    pub fn allow_outlying_intersections(&self, id: Id) -> bool {
        self.outlying_intersections.contains(&id) && self.kind(id).is_limited_path()
    }

    /// Sets whether intersections with this segment, ray, arc or sector may
    /// lie outside it, as the properties dialog does, and updates the
    /// objects that read it.
    pub fn set_allow_outlying_intersections(
        &mut self,
        id: Id,
        allowed: bool,
    ) -> Result<usize, Error> {
        if !self.exists(id) {
            return Err(Error::UnknownObject);
        }
        if !self.kind(id).is_limited_path() {
            return Err(Error::WrongKind {
                label: self.label(id).to_owned(),
                expected: LIMITED_PATHS,
                found: self.kind(id),
            });
        }
        if allowed == self.outlying_intersections.contains(&id) {
            return Ok(0);
        }
        if allowed {
            self.outlying_intersections.insert(id);
        } else {
            self.outlying_intersections.remove(&id);
        }
        Ok(self.propagate(id))
    }

    /// Gives a new object of a limited-path kind the flag of the limited
    /// path it is an image of (`GeoElement.setVisualStyleForTransformations`).
    pub(crate) fn copy_outlying_intersections(&mut self, from: Id, to: Id) {
        if self.kind(to).is_limited_path() && self.allow_outlying_intersections(from) {
            self.outlying_intersections.insert(to);
        }
    }

    /// `±∞` when `id` is an expression number whose value is infinite.
    /// GeoGebra counts such a number as defined: [`Self::value`] reports
    /// it as `Value::Number` of that infinity, and expressions that read
    /// it use the infinite value (`1 / (r - a)` with `a = ∞` is `-0`).
    pub fn infinite_number(&self, id: Id) -> Option<f64> {
        match self.defs.get(id.0)? {
            &Def::Expr(d) if d.kind().is_number() && d.angle_style == AngleStyle::Unbounded => {
                match expr::raw(self, d) {
                    expr::Raw::Num(v) if v.is_infinite() => Some(v),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The coordinates of the expression vector `id` when one of them is
    /// infinite and neither is NaN. These coordinates are also kept in
    /// [`Self::value`], as they are defined in GeoGebra.
    pub fn infinite_vector(&self, id: Id) -> Option<(f64, f64)> {
        match self.defs.get(id.0)? {
            &Def::Expr(d) if d.kind() == Kind::Vector => match expr::raw(self, d) {
                expr::Raw::Vec(x, y)
                    if (x.is_infinite() || y.is_infinite()) && !(x.is_nan() || y.is_nan()) =>
                {
                    Some((x, y))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The current value of a numeric expression over the objects of the
    /// construction, which stays unchanged. `None` when the text is not such
    /// an expression.
    pub fn numeric_value(&self, source: &str) -> Option<f64> {
        expr::argument_number(self, source)
    }

    /// Whether a numeric argument is an anonymous independent value.
    pub fn constant_numeric_argument(&self, source: &str) -> bool {
        expr::independent_number(self, source).is_some()
    }

    /// Whether the kernel evaluates `source` as numeric arithmetic over the
    /// objects of the construction, and its current value: `None` when the
    /// text is no such expression or holds anything the kernel parses
    /// without evaluating it (a list, a text, a command of the computer
    /// algebra code); otherwise `Some`, with `NaN` while an input is
    /// undefined.
    pub fn arithmetic_value(&self, source: &str) -> Option<f64> {
        expr::arithmetic_number(self, source)
    }

    /// The value of the function `id` at `x`, evaluated as GeoGebra's
    /// `GeoFunction.value` does; it may be infinite or `NaN` where the
    /// function is not defined. `None` when `id` is not a defined function.
    pub fn function_value(&self, id: Id, x: f64) -> Option<f64> {
        expr::function_value(self, id, x)
    }

    /// Every object `id` reads directly: its parents, the objects its rule
    /// or expression also reads and its list (wider than `inputs`). An
    /// object may appear more than once. A drawing that caches what it made
    /// from `id` follows these to tell whether `id` can have changed.
    pub fn reads(&self, id: Id) -> Vec<Id> {
        match self.defs.get(id.0) {
            Some(def) => {
                let mut parents = self.read_ids(def);
                if def.kind().is_number() {
                    parents.extend(self.slider_bound_parents(id));
                }
                parents.extend(self.saved_text_anchor(id));
                parents.extend(self.parsed_inputs.get(&id).into_iter().flatten().copied());
                parents
            }
            None => Vec::new(),
        }
    }

    /// Whether this definition reads a graphics view directly.
    pub fn reads_view(&self, id: Id) -> bool {
        self.view_readers.binary_search(&id.0).is_ok()
    }

    /// The result of a `Prove` or `ProveDetails` object.
    pub fn proof(&self, id: Id) -> Option<&algo::prover::ProofData> {
        self.proofs.get(&id)
    }

    pub fn chart(&self, id: Id) -> Option<&algo::charts::ChartData> {
        self.charts.get(&id)
    }

    /// Density plots are updated by the drawable of each view that shows them.
    pub fn density_plot_ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.view_readers.iter().copied().filter_map(|index| {
            matches!(self.defs[index], Def::Chart(chart) if chart.reads_view(self))
                .then_some(Id(index))
        })
    }

    pub fn set_density_plot_views(&mut self, id: Id, shown: [bool; 2]) {
        let Some(Def::Chart(def)) = self.defs.get(id.0).copied() else {
            return;
        };
        if !def.reads_view(self) {
            return;
        }
        let data = self.charts.get_mut(&id).expect("chart record");
        if data.dot_views != Some(shown) {
            data.dot_views = Some(shown);
            if shown != [false; 2] {
                self.position_density_plot(id, shown[1]);
            }
        }
    }

    /// Adding a view creates its drawable before the visibility command
    /// cascades. The other views redraw when its batch update completes.
    pub fn change_density_plot_visibility(&mut self, id: Id, added_view: Option<bool>) {
        let Some(shown) = self.chart(id).and_then(|chart| chart.dot_views) else {
            return;
        };
        if let Some(second) = added_view.filter(|&second| shown[usize::from(second)]) {
            self.position_density_plot(id, second);
        }
        self.propagate(id);
        if shown != [false; 2] {
            self.position_density_plot(id, shown[1]);
        }
    }

    /// A drawable changes the list points without cascading to objects
    /// that already copied them.
    pub(crate) fn redraw_density_plots(&mut self, second: bool) -> bool {
        let mut changed = false;
        for offset in 0..self.view_readers.len() {
            let id = Id(self.view_readers[offset]);
            if self
                .chart(id)
                .and_then(|chart| chart.dot_views)
                .is_some_and(|views| views[usize::from(second)])
            {
                changed |= self.position_density_plot(id, second);
            }
        }
        changed
    }

    /// Moves the dots of one view's drawable. The reference writes the shared
    /// coordinates of the list points there without notifying their readers;
    /// only an explicit construction update (as in
    /// `change_density_plot_visibility`) cascades.
    fn position_density_plot(&mut self, id: Id, second: bool) -> bool {
        let view = if second {
            self.second_view().unwrap_or_else(|| self.view())
        } else {
            self.view()
        };
        let Some(data) = self.charts.get_mut(&id) else {
            return false;
        };
        let changed = data.position_dots(view);
        if changed {
            data.bump_revision();
        }
        changed
    }

    pub fn stacked_dot_plots(&self) -> impl Iterator<Item = Id> + '_ {
        self.charts
            .iter()
            .filter_map(|(&id, chart)| chart.dot_stack.is_some().then_some(id))
    }

    fn update_chart(&mut self, id: Id, def: algo::charts::ChartDef) -> bool {
        let data = def.compute(self, Some(id));
        self.set_chart_data(id, data)
    }

    fn set_chart_data(&mut self, id: Id, mut data: algo::charts::ChartData) -> bool {
        if self.chart(id).is_some_and(|old| old.same(&data)) {
            return false;
        }
        data.bump_revision();
        self.values[id.0] = data.value;
        self.charts.insert(id, data);
        true
    }

    pub(crate) fn walk(&self, id: Id) -> Option<&algo::walk::WalkData> {
        self.walks.get(&id)
    }

    /// Records a walk again after its inputs changed, keeping the old record
    /// when nothing changed. The update loop and locus sampling share it.
    pub(crate) fn update_walk(&mut self, id: Id, def: algo::walk::WalkDef) -> bool {
        let mut data = def.record(self);
        if self.walk(id).is_some_and(|old| old.same(&data)) {
            return false;
        }
        data.revision = expr::new_list_value_revision();
        self.values[id.0] = data.value();
        self.walks.insert(id, data);
        true
    }

    /// Puts a saved walk record back.
    pub(crate) fn set_walk(&mut self, id: Id, data: algo::walk::WalkData) {
        self.walks.insert(id, data);
    }

    /// Sets or clears the conic record of a walk variable (see
    /// [`Self::set_walk_variable`]).
    pub(crate) fn set_walk_conic(&mut self, var: Id, record: Option<ConicData>) {
        self.walk_conics.retain(|&(id, _)| id != var);
        if let Some(record) = record {
            self.walk_conics.push((var, record));
        }
    }

    /// Puts `value` in the hidden variable `var` of a walk, without updating
    /// anything.
    pub(crate) fn set_walk_variable(&mut self, var: Id, value: Value) {
        let i = var.0;
        self.values[i] = if self.defs[i].kind() == Kind::Point {
            self.store_point_coordinates(i, value)
        } else {
            value
        };
    }

    fn record_walk(&mut self, id: Id, def: algo::walk::WalkDef) -> Value {
        let data = def.record(self);
        let value = data.value();
        self.walks.insert(id, data);
        value
    }

    pub fn charts(&self) -> impl ExactSizeIterator<Item = (Id, &algo::charts::ChartData)> {
        self.charts.iter().map(|(&id, data)| (id, data))
    }

    pub fn drawing_style(&self, id: Id) -> DrawingStyle {
        let own = self.drawing_styles.get(&id).copied();
        own.unwrap_or_else(|| self.default_drawing_style(id))
    }

    /// The style of an object of this kind that nothing styled.
    pub fn default_drawing_style(&self, id: Id) -> DrawingStyle {
        let mut style = DrawingStyle::default();
        if self.exists(id) {
            match self.kind(id) {
                Kind::PieChart => {
                    style.show_label = false;
                    style.line_thickness = 0;
                }
                Kind::Text => style.show_label = false,
                Kind::Point if self.turtle(id).is_some() => {
                    style.line_thickness = DrawingStyle::GRAPHICS_THICKNESS;
                }
                Kind::Number | Kind::Angle if self.has_slider_bounds(id) => {
                    style.line_thickness = 10;
                }
                Kind::Number => style.line_thickness = 4,
                Kind::Point | Kind::Boolean | Kind::Button | Kind::InputBox | Kind::Image => {}
                Kind::Function if matches!(self.def(id), Def::Chart(_)) => {}
                Kind::Polygon | Kind::Locus => {
                    style.show_label = false;
                    style.line_thickness = DrawingStyle::GRAPHICS_THICKNESS;
                }
                _ => style.line_thickness = DrawingStyle::GRAPHICS_THICKNESS,
            }
        }
        style
    }

    pub fn set_drawing_style(&mut self, id: Id, mut style: DrawingStyle) {
        style.layer = style.layer.min(9);
        let color_changed = style.color != self.drawing_style(id).color;
        self.drawing_layers |= 1 << style.layer;
        self.undrawn_starts.remove(&id);
        self.drawing_styles.insert(id, style);
        if color_changed {
            self.refresh_tables_for_style(id);
        }
    }

    pub fn drawing_layers(&self) -> impl Iterator<Item = u8> {
        let layers = self.drawing_layers | 1;
        (0..=9).filter(move |layer| layers & (1 << layer) != 0)
    }

    /// Classic drawing order: layer, object-class priority, construction order.
    pub fn drawing_order(&self, id: Id) -> (u8, u8, Id) {
        let priority = match self.kind(id) {
            Kind::Image => 20,
            Kind::List => 40,
            Kind::Polygon => 50,
            Kind::PolyLine => 51,
            Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector => 70,
            Kind::Number | Kind::Angle | Kind::PieChart => 80,
            Kind::Function | Kind::Curve => 90,
            Kind::Line => 100,
            Kind::Ray | Kind::Segment => 110,
            Kind::Vector => 120,
            Kind::Locus => 130,
            Kind::Point => 140,
            _ => 150,
        };
        (self.drawing_style(id).layer, priority, id)
    }

    /// Endpoints of a segment defined by two point objects.
    pub fn segment_endpoints(&self, id: Id) -> Option<(Id, Id)> {
        match self.def(id) {
            Def::Segment(start, end) => Some((start, end)),
            _ => None,
        }
    }

    /// The point objects a segment runs between: its two points, or the
    /// vertices of a side of a regular polygon when both are objects.
    pub fn side_endpoints(&self, id: Id) -> Option<(Id, Id)> {
        match self.def(id) {
            Def::Polygon(algo::polygon::PolygonDef::RegularSide { poly, k, .. }) => {
                algo::polygon::regular_side_points(self, poly, k)
            }
            _ => self.segment_endpoints(id),
        }
    }

    /// The vertices of a polygon or polyline in order, `None` for a vertex
    /// that is undefined. Nothing for any other object, and nothing for a
    /// regular polygon that is undefined.
    pub fn vertices(&self, id: Id) -> algo::polygon::Vertices<'_> {
        algo::polygon::Vertices::of(self, id)
    }

    /// Polygon vertices for a bounded query. Charges for preparing the shape
    /// and for reading every vertex, including mappings along transformed paths.
    /// Returns `None` on exhaustion or when a clipped contour is not cached.
    pub fn vertices_with_work(
        &self,
        id: Id,
        work_left: &mut usize,
    ) -> Option<algo::polygon::Vertices<'_>> {
        algo::polygon::Vertices::with_work(self, id, work_left)
    }

    /// How many ids the stored lists hold together.
    #[cfg(test)]
    pub(crate) fn stored_ids(&self) -> usize {
        self.lists.len()
    }

    /// The objects computed from `id`.
    pub(crate) fn children(&self, id: Id) -> impl DoubleEndedIterator<Item = Id> + '_ {
        self.children.get(id.0).into_iter().flat_map(Children::iter)
    }

    pub(crate) fn children_slice(&self, id: Id) -> Option<&[Id]> {
        match self.children.get(id.0)? {
            Children::Small(ids) => Some(ids),
            Children::Large(_) => None,
        }
    }

    pub(crate) fn child_count(&self, id: Id) -> usize {
        self.children.get(id.0).map_or(0, Children::len)
    }

    /// The IDs whose current rules read this object.
    pub fn direct_dependents(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        self.children(id)
    }

    /// The construction algorithms reached by SelectionManager and
    /// CopyPaste. An endpoint listener does not make an algorithm, but
    /// a formula using that same endpoint must still be included.
    pub fn algorithm_dependents(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        self.direct_dependents(id)
            .filter(move |&child| !self.is_slider_listener(id, child))
    }

    fn is_slider_listener(&self, parent: Id, child: Id) -> bool {
        self.saved_slider_bounds.contains_key(&child)
            && (self.is_free_scalar(child)
                || self.slider_bound_parents(child).any(|end| end == parent)
                    && !self.read_ids(&self.def(child)).contains(&parent))
    }

    /// Whether `child` stays when `parent` is deleted: its edge only updates
    /// a spreadsheet lookup or range, or it is a slider, which listens to
    /// the objects at its ends (`GeoNumeric.minMaxListeners`).
    /// The deletion traversal also pays for inspecting the formula.
    pub fn outlives(&self, child: Id, parent: Id, remaining: &mut usize) -> Result<bool, String> {
        match self.def(child) {
            Def::Expr(def) if crate::spreadsheet::Address::parse(self.label(parent)).is_some() => {
                expr::spreadsheet_watch_only(
                    self,
                    def,
                    parent,
                    remaining,
                    self.is_late_cell_input(child, parent),
                )
            }
            _ => Ok(self.is_free_scalar(child)),
        }
    }

    /// Checks a definition and computes the value it would have if it were
    /// added now, without adding it.
    pub(crate) fn evaluate(&self, def: Def) -> Result<Value, Error> {
        self.check(&def)?;
        let def = algo::intersect::prepare(self, def);
        if let Some(tangent) = TangentDef::of(def) {
            let mut state = TangentState::default();
            state.refresh(self, tangent, self.continuous_conic_intersections);
            return Ok(state.value(tangent).unwrap_or(Value::Undefined));
        }
        let hint = algo::intersect::hint(self, &def);
        Ok(self.compute_with(def, |_| hint).cartesian())
    }

    fn record_proof(&mut self, id: Id, def: algo::prover::ProveDef) -> Value {
        let mut intersections = std::mem::take(&mut self.proof_intersections);
        let data = def.record(self, &mut intersections);
        self.proof_intersections = intersections;
        let value = data.value;
        self.proofs.insert(id, data);
        value
    }

    /// The construction built again from its file (`clearConstruction`
    /// and `processXML` of an undo step): every proof is decided again in
    /// the state the objects are in, with fresh helpers, and what reads a
    /// proof follows.
    pub fn decide_proofs_again(&mut self) {
        let proofs: Vec<usize> = (0..self.defs.len())
            .filter(|&i| matches!(self.defs[i], Def::Prove(_)))
            .collect();
        if proofs.is_empty() {
            return;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for i in proofs {
            dirty.insert(self.evaluation_rank(Id(i)));
        }
        self.proof_intersections = Default::default();
        self.propagate_dirty_with(
            dirty.clone(),
            0,
            Propagation::Redefinition {
                refresh: DefinitionRefresh::Selected(dirty),
                rebuild_records: false,
                refresh_proofs: true,
            },
        );
    }

    pub(crate) fn rewrite_proof_statement(&mut self, statement: Id) -> bool {
        if !matches!(self.def(statement), Def::Expr(_)) {
            return false;
        }
        let mut intersections = std::mem::take(&mut self.proof_intersections);
        let can_rewrite = algo::prover::can_rewrite_statement(self, statement, &mut intersections);
        self.proof_intersections = intersections;
        can_rewrite && expr::replace_distance_operands(self, statement)
    }

    /// The current length of the construction and of its lists, to return to
    /// with [`Construction::rollback`].
    ///
    /// The contract: a checkpoint can be rolled back to as long as no
    /// rollback has run since it was taken, whatever was added in between.
    /// Any rollback, to this checkpoint or to another one, makes every
    /// checkpoint taken before it stale, even one that it did not cut (a
    /// later rollback to an earlier checkpoint is refused too): take a new
    /// checkpoint after each rollback. A checkpoint belongs to the
    /// construction it was taken from.
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            len: self.defs.len(),
            lists: self.lists.len(),
            exprs: self.exprs.len(),
            frozen_line_starts: self.frozen_line_starts.len(),
            proof_intersections: self.proof_intersections.checkpoint(),
            image_assets: self.images.asset_count(),
            step: self.step,
            tool_lines: self.tool_lines,
            look_requests: self.look_requests.len(),
            generation: self.generation,
            protocol: self.protocol_checkpoint(),
        }
    }

    fn protocol_checkpoint(&self) -> Option<ProtocolCheckpoint> {
        if self.protocol.iter().all(|&i| {
            #[cfg(test)]
            PROTOCOL_CHECKPOINT_VISITS.with(|visits| visits.set(visits.get() + 1));
            self.children(Id(i)).next().is_none()
        }) {
            return None;
        }
        let mut reference = self
            .protocol_history
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let history = reference.upgrade().unwrap_or_else(|| {
            let history = Arc::new(ProtocolHistory::default());
            *reference = Arc::downgrade(&history);
            history
        });
        let mut frames = history.lock().unwrap_or_else(|e| e.into_inner());
        ProtocolFrame::merge_unused_tail(&mut frames);
        let live = Arc::new(());
        let frame = frames.len();
        frames.push(ProtocolFrame {
            live: Arc::downgrade(&live),
            before: BTreeMap::new(),
        });
        drop(frames);
        Some(ProtocolCheckpoint {
            history,
            frame,
            _live: live,
        })
    }

    fn protocol_record(&self, i: usize) -> Option<ProtocolRecord> {
        let fields = match self.defs[i] {
            Def::Expr(d) if expr::list_record_revision(self, d).is_some() => {
                ProtocolFields::ListExpression(d, Box::new(expr::list_records(self, d)))
            }
            Def::GeneralConic(_) | Def::Equation(_) => {
                ProtocolFields::Conic(Box::new(self.conics[self.conic_slot(i)?].1))
            }
            Def::Arc(_) => ProtocolFields::Arc(Box::new(self.arcs[self.arc_slot(i)?].1)),
            Def::Path(_) => ProtocolFields::Path(self.paths[self.path_slot(i)?].1),
            Def::Point(PointDef::Closest { path, .. })
                if matches!(self.kind(path), Kind::Circle | Kind::Conic | Kind::Curve) =>
            {
                ProtocolFields::ClosestPath(self.closest_path_parameters.get(&i).copied())
            }
            Def::Lines(
                LineDef::AngleBisectorPoints { .. } | LineDef::AngleBisectorLines { .. },
            ) => ProtocolFields::Bisector(self.hidden_bisector_normals.get(&i).copied()),
            Def::Polygon(PolygonDef::RegularVertex { .. }) => ProtocolFields::Vertex,
            Def::Point(PointDef::InequalityVertex { owner, .. }) => {
                ProtocolFields::InequalityVertex {
                    pending: self.inequality_helpers.pending.contains(&Id(i)),
                    history: (owner == Id(i))
                        .then(|| self.inequality_helpers.history(owner))
                        .flatten(),
                }
            }
            def if def.kind() == Kind::Circle => {
                let circle = self
                    .circle_records
                    .binary_search_by_key(&i, |&(owner, _)| owner)
                    .ok()
                    .map(|slot| self.circle_records[slot].1);
                ProtocolFields::Circle(circle)
            }
            _ => return None,
        };
        Some(ProtocolRecord {
            value: self.stored_value(Id(i)),
            fields,
        })
    }

    /// Where to start searching a family of generated labels (`c0, c1, ...`,
    /// `p_{1}, p_{2}, ...`): every index below it is taken by an object of
    /// the construction (or reserved), so the search for the first free label
    /// gives the same result as one that starts at the beginning, without
    /// scanning the labels again for every new object.
    pub(crate) fn label_hint(&self, family: &str) -> usize {
        let hints = self.label_hints.lock().unwrap_or_else(|e| e.into_inner());
        hints.get(family).copied().unwrap_or(0)
    }

    /// Records that every index below `start` of `family` is taken.
    pub(crate) fn set_label_hint(&self, family: &str, start: usize) {
        let mut hints = self.label_hints.lock().unwrap_or_else(|e| e.into_inner());
        let slot = hints.entry(family.to_string()).or_insert(0);
        *slot = (*slot).max(start);
    }

    /// Removes every object added after `at`, newest first, together with
    /// the edges from its parents, the lists and the expression entries
    /// stored since. No object may have been moved in between.
    ///
    /// `at` must have been taken from this construction after its last
    /// rollback (see [`Construction::checkpoint`]); otherwise the
    /// construction is left exactly as it is and [`StaleCheckpoint`] is
    /// returned. A rollback that succeeds makes every checkpoint taken so far
    /// stale, `at` included. Checking costs four comparisons; adding objects
    /// and updating them pay nothing for it.
    pub fn rollback(&mut self, at: Checkpoint) -> Result<(), StaleCheckpoint> {
        if at.generation != self.generation
            || at.len > self.defs.len()
            || at.lists > self.lists.len()
            || at.exprs > self.exprs.len()
        {
            return Err(StaleCheckpoint);
        }
        self.discard_since(at);
        self.invalidate_checkpoints();
        Ok(())
    }

    /// The work of [`Construction::rollback`], for an all-or-nothing step
    /// inside one call of the kernel (a command that makes several objects):
    /// `at` was taken in that call, so every checkpoint the caller holds lies
    /// at or before it and stays valid, and the generation does not change.
    pub(crate) fn discard_since(&mut self, at: Checkpoint) {
        debug_assert_eq!(at.generation, self.generation, "a checkpoint of this call");
        self.tool_lines = at.tool_lines;
        self.tool_runs.split_off(&Id(at.len));
        self.discard_tool_instances_since(at.len);
        self.discard_tool_looks_since(at.len);
        self.controls
            .truncate(self.controls.partition_point(|(id, _)| id.0 < at.len));
        self.images.discard_since(at.len, at.image_assets);
        self.charts.split_off(&Id(at.len));
        self.discard_dot_plot_views_since(at.len);
        self.walks.split_off(&Id(at.len));
        self.optimizers
            .truncate(self.optimizers.partition_point(|id| id.0 < at.len));
        self.proofs.split_off(&Id(at.len));
        self.proof_intersections.truncate(at.proof_intersections);
        self.segment_carriers.split_off(&Id(at.len));
        self.output_labels.split_off(&Id(at.len));
        if let Some(held) = &mut self.held_outputs {
            held.split_off(&Id(at.len));
        }
        self.labelled_saved_slots.split_off(&Id(at.len));
        self.output_label_changes.discard_since(at.len);
        for (id, stroke) in self.strokes.split_off(&Id(at.len)) {
            if matches!(
                self.defs[id.0],
                Def::Vector(VectorDef::ApplyMatrix {
                    kind: Kind::PenStroke,
                    ..
                })
            ) {
                self.attached_stroke_points -= stroke.points.len();
            }
        }
        self.cut_strokes.split_off(&Id(at.len));
        self.turtles.truncate(Id(at.len));
        self.animations.split_off(&Id(at.len));
        for animation in self.animations.values_mut() {
            animation.drop_speed_object_from(at.len);
        }
        if !self.has_animations() {
            self.animation_running = false;
        }
        self.random_sliders.split_off(&Id(at.len));
        self.random_points
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .split_off(&Id(at.len));
        self.discard_arbitrary_constants_since(at.len);
        self.path_animation_values.split_off(&Id(at.len));
        self.look_requests.truncate(at.look_requests);
        self.look_requests.retain(|(id, _)| id.0 < at.len);
        self.slider_styles.split_off(&Id(at.len));
        self.slider_default_slots.split_off(&Id(at.len));
        self.slider_labels.split_off(&Id(at.len));
        self.input_box_styles.split_off(&Id(at.len));
        self.undrawn_starts.split_off(&Id(at.len));
        self.unmeasured_paths.split_off(&Id(at.len));
        self.attached_starts.split_off(&Id(at.len));
        self.late_input_links
            .retain(|field, linked| field.0 < at.len && linked.0 < at.len);
        self.checkbox_styles.split_off(&Id(at.len));
        self.free_booleans
            .truncate(self.free_booleans.partition_point(|id| id.0 < at.len));
        self.drawing_styles.split_off(&Id(at.len));
        self.appearances.split_off(&Id(at.len));
        self.anchor_paths.discard_since(Id(at.len));
        self.outlying_intersections.split_off(&Id(at.len));
        self.appearance_channels.split_off(&Id(at.len));
        self.channel_words = None;
        self.equation_forms.retain(|id, _| id.0 < at.len);
        self.coordinate_styles.retain(|id, _| id.0 < at.len);
        self.symbolic.retain(|id, _| id.0 < at.len);
        self.construction_sources.retain(|id, source| {
            if id.0 < at.len {
                true
            } else {
                self.definition_source_bytes -= source.len();
                false
            }
        });
        for source in self.file_definitions.split_off(&Id(at.len)).into_values() {
            self.definition_source_bytes -= source.len();
        }
        self.frozen_line_starts
            .retain(|_, &mut (_, _, order, _)| order < at.frozen_line_starts);
        // A saved text start point is a dependency. Keep its presentation
        // until its edge has been unregistered, as in GeoText.doRemove.
        for id in (at.len..self.defs.len()).rev().map(Id) {
            if let Def::IntersectCircles { c1, c2, .. } = self.defs[id.0] {
                if self
                    .indexed_circles
                    .get(&(c1, c2))
                    .is_some_and(|(owner, _)| *owner == id.0)
                {
                    self.indexed_circles.remove(&(c1, c2));
                }
            }
            for parent in self.reads(id) {
                if parent.0 < at.len {
                    self.children[parent.0].remove(id);
                }
            }
            if let (Def::Polygon(PolygonDef::RegularVertex { k, .. }), Some(owner)) =
                (self.def(id), self.output_owner(id))
            {
                self.regular_vertices.remove(&(owner, k));
            }
        }
        self.parsed_inputs.split_off(&Id(at.len));
        self.pending_parsed_inputs.split_off(&Id(at.len));
        self.discard_cell_lookups_since(at.len);
        let mut removed_inputs = BTreeSet::new();
        self.parsed_inputs.retain(|&child, parents| {
            let before = parents.len();
            parents.retain(|parent| parent.0 < at.len);
            if before != parents.len() {
                removed_inputs.insert(child);
            }
            !parents.is_empty()
        });
        self.discard_text_presentations(at.len);
        self.restore_rigid_removals(at.len);
        let mut first_removed = self.elements.len();
        while self.defs.len() > at.len {
            self.defs.pop();
            self.values.pop();
            self.children.pop();
            self.hints.pop();
            if let Some(ProtocolEntry::Element(index)) = self.element_of.pop() {
                first_removed = first_removed.min(index as usize);
            }
            if let Some(label) = self.labels.pop() {
                if self.by_label.get(&label) == Some(&Id(self.defs.len())) {
                    self.by_label.remove(&label);
                    self.object_scripts.remove(&label);
                }
                if let Some(address) = crate::spreadsheet::Address::parse(&label) {
                    if self.spreadsheet_slots.get(&address) == Some(&Id(self.defs.len())) {
                        self.spreadsheet_slots.remove(&address);
                    }
                }
                self.blank_cells.remove(&Id(self.defs.len()));
                self.hidden_cells.remove(&Id(self.defs.len()));
                self.shown_blank_cells.remove(&Id(self.defs.len()));
                self.cell_inputs.remove(&Id(self.defs.len()));
            }
        }
        self.slider_animation_options.retain(|id, options| {
            options.speed_slot = options.speed_slot.filter(|slot| slot.0 < at.len);
            for input in &mut options.previous_bounds {
                *input = input.filter(|slot| slot.0 < at.len);
            }
            id.0 < at.len
        });
        self.transient_slider_inputs.retain(|id| id.0 < at.len);
        self.retired_speed_readers.retain(|id| id.0 < at.len);
        self.twice_listed_roots.retain(|id| id.0 < at.len);
        self.inactive_speed_inputs
            .retain(|(parent, speed)| parent.0 < at.len && speed.0 < at.len);
        self.saved_slider_bounds.retain(|&id, bounds| {
            let keep = id.0 < at.len
                && bounds
                    .iter()
                    .flatten()
                    .all(|bound| bound.exists_before(at.len));
            if !keep && id.0 < at.len {
                if self
                    .sliders
                    .binary_search_by_key(&id.0, |&(owner, ..)| owner)
                    .is_err()
                {
                    self.slider_default_slots.remove(&id);
                }
                for parent in bounds
                    .iter()
                    .flatten()
                    .filter_map(|bound| bound.dependency())
                {
                    if let Some(children) = self.children.get_mut(parent.0) {
                        children.remove(id);
                    }
                }
            }
            keep
        });
        self.evaluation_order.discard_since(at.len);
        self.proof_order.discard_since(at.len);
        if self
            .self_circle_outputs
            .last()
            .is_some_and(|id| id.0 >= at.len)
        {
            self.self_circle_outputs.retain(|id| id.0 < at.len);
            self.rebuild_self_circle_updates();
        }
        // A removed object may have opened an element before a surviving
        // one if it was created after navigating back. Normally only the
        // tail changes, so a brief probe need not scan the whole protocol.
        let elements_changed = first_removed < self.elements.len();
        if elements_changed {
            if self.elements[first_removed..]
                .iter()
                .all(|&id| id as usize >= at.len)
            {
                self.elements.truncate(first_removed);
            } else {
                self.elements.retain(|&id| (id as usize) < at.len);
                self.reindex_elements_from(first_removed);
            }
        }
        let step = at.step.min(self.elements.len());
        let step_changed = self.step != step;
        self.step = step;
        self.protocol
            .truncate(self.protocol.partition_point(|&i| i < at.len));
        self.view_readers
            .truncate(self.view_readers.partition_point(|&i| i < at.len));
        self.lists.truncate(at.lists.min(self.lists.len()));
        self.exprs.truncate(at.exprs, at.len);
        self.redefinitions.split_off(&Id(at.len));
        self.function_values.split_off(&Id(at.len));
        self.cas_symbols.split_off(&Id(at.len));
        self.cas_nan.split_off(&Id(at.len));
        self.inequality_helpers.truncate(at.len);
        self.function_roots.clear();
        self.clips.clear();
        self.analysis.clear();
        self.analysis.truncate(at.len);
        self.interrupted.split_off(&at.len);
        self.conic_intersections.truncate(
            self.conic_intersections
                .partition_point(|&(owner, _)| owner < at.len),
        );
        self.homogeneous_points.split_off(&at.len);
        self.normalized_directions.split_off(&at.len);
        self.hidden_bisector_normals.split_off(&at.len);
        self.closest_path_parameters.split_off(&at.len);
        self.text_boxes.split_off(&at.len);
        self.tangent_outputs.truncate(
            self.tangent_outputs
                .partition_point(|output| output.owner < at.len),
        );
        while self
            .line_conic_outputs
            .last()
            .is_some_and(|output| output.owner >= at.len)
        {
            let output = self.line_conic_outputs.pop().expect("line/conic output");
            match output.prior {
                Some(prior) => {
                    self.line_conic_pairs.insert(output.key, prior);
                }
                None => {
                    self.line_conic_pairs.remove(&output.key);
                }
            }
        }
        while self
            .conics
            .last()
            .is_some_and(|&(owner, _)| owner >= at.len)
        {
            self.conics.pop();
        }
        while self.paths.last().is_some_and(|&(owner, _)| owner >= at.len) {
            self.paths.pop();
        }
        self.list_paths.discard_since(at.len);
        self.take_back_locus_drivers(at.len);
        self.circle_records.truncate(
            self.circle_records
                .partition_point(|&(owner, _)| owner < at.len),
        );
        while self.arcs.last().is_some_and(|&(owner, _)| owner >= at.len) {
            self.arcs.pop();
        }
        self.common_tangents.truncate(
            self.common_tangents
                .partition_point(|&(owner, _)| owner < at.len),
        );
        while self
            .equations
            .last()
            .is_some_and(|&(owner, _)| owner >= at.len)
        {
            self.equations.pop();
        }
        self.implicit_curves.truncate(
            self.implicit_curves
                .partition_point(|(owner, _)| *owner < at.len),
        );
        while self.loci.last().is_some_and(|&(owner, _)| owner >= at.len) {
            self.loci.pop();
        }
        self.locus_copies.split_off(&(at.len, 0));
        while self
            .calculus
            .last()
            .is_some_and(|&(owner, _)| owner >= at.len)
        {
            if let Some((_, record)) = self.calculus.pop() {
                self.calculus_nodes -= record.size();
            }
        }
        while self
            .sliders
            .last()
            .is_some_and(|&(owner, _, _)| owner >= at.len)
        {
            self.sliders.pop();
        }
        self.restore_rigid_points(at.len);
        // Labels became free again, so the hints may be too high.
        self.label_hints
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        let records = at.protocol.map_or_else(BTreeMap::new, |checkpoint| {
            let mut frames = checkpoint.history.lock().unwrap_or_else(|e| e.into_inner());
            let mut records = std::mem::take(&mut frames[checkpoint.frame].before);
            for frame in frames.drain(checkpoint.frame + 1..) {
                for (i, record) in frame.before {
                    records.entry(i).or_insert(record);
                }
            }
            records
        });
        if (step_changed || elements_changed || !records.is_empty()) && !self.protocol.is_empty() {
            let mut dirty = std::mem::take(&mut self.dirty);
            dirty.fit(self.len());
            let restored = self.restore_protocol_records(records, &mut dirty);
            self.queue_protocol_readers(&mut dirty);
            self.propagate_dirty_with(dirty, 0, Propagation::RestoreProtocol(&restored));
        }
        if !removed_inputs.is_empty() {
            let mut dirty = std::mem::take(&mut self.dirty);
            dirty.fit(self.len());
            for child in removed_inputs {
                dirty.insert(self.evaluation_rank(child));
            }
            self.propagate_dirty(dirty, 0);
        }
    }

    fn restore_protocol_records(
        &mut self,
        records: BTreeMap<usize, ProtocolRecord>,
        dirty: &mut DirtySet,
    ) -> Vec<usize> {
        let mut restored = Vec::with_capacity(records.len());
        let len = self.len();
        for (i, record) in records.into_iter().take_while(|(i, _)| *i < len) {
            let recompute = matches!(record.fields, ProtocolFields::ListExpression(..));
            match record.fields {
                ProtocolFields::Circle(Some(circle)) => {
                    self.store_circle_record(i, circle);
                }
                ProtocolFields::Circle(None) => {
                    self.forget_circle_record(i);
                }
                ProtocolFields::Conic(conic) => {
                    if let Some(slot) = self.conic_slot(i) {
                        self.conics[slot].1 = *conic;
                    }
                }
                ProtocolFields::Arc(arc) => {
                    if let Some(slot) = self.arc_slot(i) {
                        self.arcs[slot].1 = *arc;
                    }
                }
                ProtocolFields::Path(path) => {
                    if let Some(slot) = self.path_slot(i) {
                        self.paths[slot].1 = path;
                    }
                }
                ProtocolFields::Bisector(Some(normal)) => {
                    self.hidden_bisector_normals.insert(i, normal);
                }
                ProtocolFields::Bisector(None) => {
                    self.hidden_bisector_normals.remove(&i);
                }
                ProtocolFields::ClosestPath(Some(parameter)) => {
                    self.closest_path_parameters.insert(i, parameter);
                }
                ProtocolFields::ClosestPath(None) => {
                    self.closest_path_parameters.remove(&i);
                }
                ProtocolFields::Vertex => {}
                ProtocolFields::ListExpression(def, fields) => {
                    // The expression must also rebuild its raw result and
                    // element slots from the restored helper records.
                    expr::restore_list_records(self, def, *fields);
                    dirty.insert(self.evaluation_rank(Id(i)));
                }
                ProtocolFields::InequalityVertex { pending, history } => {
                    let id = Id(i);
                    if matches!(self.def(id), Def::Point(PointDef::InequalityVertex { owner, .. }) if owner == id)
                    {
                        self.inequality_helpers.restore_history(id, history);
                    }
                    if pending {
                        self.inequality_helpers.pending.insert(id);
                    } else {
                        self.inequality_helpers.pending.remove(&id);
                    }
                }
            }
            self.values[i] = self.store_point_coordinates(i, record.value);
            if !recompute {
                restored.push(i);
            }
            for child in self.children[i].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        restored
    }

    fn invalidate_checkpoints(&mut self) {
        self.generation += 1;
        *self
            .protocol_history
            .get_mut()
            .unwrap_or_else(|e| e.into_inner()) = Weak::new();
    }

    /// How many times the object was given another definition in place: by a
    /// line typed over it, or by a rigid polygon that took the point over. A
    /// cache key for the texts made from it within this construction: neither
    /// the handle in a [`Def`] (an equation keeps it) nor the [`Value`] (a
    /// function has only one) tells two definitions apart.
    pub fn redefinition_count(&self, id: Id) -> u64 {
        self.redefinitions.get(&id).copied().unwrap_or(0)
    }

    /// Stages a single definition and installs it at the existing object ID.
    pub(crate) fn redefine(
        &mut self,
        id: Id,
        assign_equation_value: bool,
        define: impl FnOnce(&mut Self) -> Result<Option<Id>, String>,
    ) -> Result<Option<Id>, String> {
        let replaced = self.replace_definition(id, assign_equation_value, define)?;
        self.count_redefinition(id);
        Ok(replaced)
    }

    fn count_redefinition(&mut self, id: Id) {
        *self.redefinitions.entry(id).or_default() += 1;
        // A new algorithm follows each of its inputs.
        self.inactive_speed_inputs
            .retain(|&(_, reader)| reader != id);
    }

    fn replace_definition(
        &mut self,
        id: Id,
        assign_equation_value: bool,
        define: impl FnOnce(&mut Self) -> Result<Option<Id>, String>,
    ) -> Result<Option<Id>, String> {
        let sets_constants = std::mem::take(&mut self.sets_constants);
        let label = self.label(id).to_owned();
        let refuse = |reason| format!("object `{label}` already exists: {reason}");
        self.redefined_chart = None;
        if self.outside_tool(id) {
            return Err(refuse("a tool cannot change it"));
        }
        if self.tool_outputs(id).is_some_and(|run| run.len() > 1) {
            return Err(refuse("a tool made other objects with it"));
        }
        let old = self.def(id);
        let locus_inputs = self.locus_order_inputs().map_err(refuse)?;
        let dependents = self
            .replacement_dependents(id, &locus_inputs)
            .map_err(refuse)?;
        let old_reads: BTreeMap<_, _> = dependents
            .into_iter()
            .chain(std::iter::once(id))
            .map(|child| {
                let mut parents = self.reads(child);
                parents.sort_unstable();
                parents.dedup();
                (child, parents)
            })
            .collect();

        let checkpoint = self.checkpoint();
        let scripts = self.object_scripts.remove(&label);
        self.by_label.remove(&label);
        self.replacement_target = Some(id);
        let result = define(self);

        if let Ok(Some(new)) = &result {
            let new_def = self.def(*new);
            let same_polygon = match (old, new_def) {
                (
                    Def::Polygon(PolygonDef::Polygon(vertices)),
                    Def::Polygon(PolygonDef::Polygon(other)),
                ) => self.list(vertices) == self.list(other),
                _ => false,
            };
            let same_random =
                self.has_own_random_draws(id) && expr::same_definition(self, old, new_def);
            if new.0 == checkpoint.len && (same_polygon || same_random) {
                // Construction.replace updates the existing algorithm when
                // the definition matches, including its labelled outputs.
                self.replacement_target = None;
                if same_random && expr::is_named_list_shuffle(self, new_def) {
                    // The submitted algorithm has no labelled output, but
                    // its input still updates it until an XML reload.
                    self.relabel_outputs(&[*new], &[&format!("\0shuffle{}", new.0)]);
                    if let Some(address) = crate::spreadsheet::Address::parse(&label) {
                        self.spreadsheet_slots.insert(address, id);
                    }
                } else {
                    self.discard_since(checkpoint);
                }
                if let Some(scripts) = scripts {
                    self.object_scripts.insert(label.clone(), scripts);
                }
                self.by_label.insert(label, id);
                let mut dirty = std::mem::take(&mut self.dirty);
                dirty.fit(self.len());
                dirty.insert(self.evaluation_rank(id));
                self.propagate_dirty(dirty, 0);
                return Ok(Some(id));
            }
        }

        let replacement = (|| {
            let new = result
                .map_err(|error| {
                    if error.contains(&format!("unknown object `{label}`")) {
                        refuse("a replacement cannot read itself")
                    } else {
                        error
                    }
                })?
                .ok_or_else(|| refuse("a replacement must define an object"))?;
            let new_bounds = self.saved_slider_bounds.get(&new).copied().or_else(|| {
                self.slider_interval(new).map(|(min, max)| {
                    [
                        Some(slider::Bound::Literal(min)),
                        Some(slider::Bound::Literal(max)),
                    ]
                })
            });
            let old_bounds = self.saved_slider_bounds.get(&id).copied();
            let def = self.defs[new.0];
            // An angle is a number and a circle a conic to an input box
            // (`InputBoxProcessor.createRedefinitionRule`).
            let input_kind = |kind| match kind {
                Kind::Angle => Kind::Number,
                Kind::Circle => Kind::Conic,
                kind => kind,
            };
            // An expression with dependencies in a formula editor can
            // turn an angle into a number on replacement. A bare name
            // has already been checked by InputBoxProcessor's class rule.
            if self.input_box_replacement.is_some_and(|field| {
                self.input_box_link(field) == Some(id)
                    && (input_kind(def.kind()) != input_kind(old.kind())
                        || !self.symbolic_mode(field)
                            && old.kind() == Kind::Angle
                            && def.kind() == Kind::Number
                            && !self.read_ids(&def).is_empty())
            }) {
                return Err(refuse("the input box must keep the linked object's kind"));
            }
            let same_algorithm = old == def
                && matches!(old, Def::Line(..) | Def::Point(PointDef::ViewCorner { .. }));
            let typed_conic = matches!(
                (old, def),
                (Def::Equation(a), Def::Equation(b)) if a.conic && b.conic
            );
            let free_equation = assign_equation_value
                && matches!(
                    (old, def), (Def::Equation(a), Def::Equation(b))
                        if a.conic == b.conic
                            && self.read_ids(&old).is_empty()
                            && self.read_ids(&def).is_empty()
                );
            // an image placed anew (`ImageCornerModel`, `CenterImageModel`,
            // `AbsoluteScreenLocationModel`) stays the same image
            let image = matches!((old, def), (Def::Image(_), Def::Image(_)));
            let childless_vector = self.children[id.0].is_empty()
                && matches!(
                    (old, def),
                    (
                        Def::Vector(VectorDef::Between(..) | VectorDef::Free { .. }),
                        Def::Vector(VectorDef::Between(..) | VectorDef::Free { .. })
                    )
                );
            let childless_numeric_locus = self.children[id.0].is_empty()
                && matches!(
                    (old, def),
                    (
                        Def::Locus(LocusDef::Numeric(_)),
                        Def::Locus(LocusDef::Numeric(_))
                    )
                );
            // The input bar can turn X from a point or an ordinary
            // line into a parametric line and back. Keep the kind and
            // cycle checks below for every other reader of X.
            let can_switch = |d| {
                redefinable(d)
                    || matches!(
                        d,
                        Def::Equation(EquationDef { conic: false, .. })
                            | Def::Line(..)
                            | Def::Parallel { .. }
                            | Def::Perpendicular { .. }
                    )
            };
            let parametric = (self.is_parametric_line(new) && can_switch(old))
                || (self.is_parametric_line(id) && can_switch(def));
            // Construction.replace can substitute a new independent
            // slider for a dependent number, including a measurement.
            // Its numeric readers can follow either scalar class.
            let scalar_slider = old.kind().is_number()
                && !old.is_free()
                && def.free_scalar().is_some()
                && (new_bounds.is_some() || self.has_slider_bounds(id));
            // `k = Point({1, 2})` typed over a free number or boolean, or
            // over the point an earlier `Point({..})` made. CmdPoint
            // (112919f, reference/CmdPoint.java:58) gives the one output of
            // an AlgoPointsFromList whose only input is the unlabelled
            // literal list. Construction.replace
            // (reference/Construction.java:1496) removes the old object and
            // adds that point under its name whenever `!oldGeo.hasChildren()`
            // whatever the new class is, and a min/max listener of a slider
            // is no algorithm child. Only this shape is let through: any
            // algorithm reader of the old object, a list that reads another
            // object, a named list or a list of several rows keeps the
            // refusals below.
            let list_point = self.is_literal_list_point(def, checkpoint.len)
                && self.algorithm_dependents(id).next().is_none()
                && (self.is_literal_list_point(old, 0)
                    || old.is_free() && (old.kind().is_number() || old.kind() == Kind::Boolean));
            let compatible = scalar_slider
                || parametric
                || same_algorithm
                || typed_conic
                || free_equation
                || image
                || childless_vector
                || childless_numeric_locus
                || list_point;
            if !redefinable(old) && !compatible {
                self.redefined_chart = self.redefined_parts_of(id, new);
                return Err(refuse("this definition cannot be replaced in place"));
            }
            if new.0 < checkpoint.len
                || self.len() != new.0 + 1
                || self.by_label.get(&label) != Some(&new)
                || self.labels[checkpoint.len..new.0]
                    .iter()
                    .any(|aux| !aux.starts_with('\0'))
            {
                return Err(refuse("a replacement must have one visible output"));
            }
            if !redefinable(def) && !compatible {
                return Err(refuse("this replacement cannot be installed in place"));
            }
            // Construction.replace (112919f, reference/Construction.java:1496)
            // asks `!oldGeo.hasChildren()` whatever the class of the new
            // object is, and `newGeo.moveDependencies(oldGeo)` only moves the
            // min/max listeners when the new object is a GeoNumeric
            // (reference/GeoNumeric.java:1725): a vector, a text, a point, a
            // list or any other class leaves each slider with the number it
            // had at that end, exactly as a boolean does. A boolean can also
            // be followed through a rebuild (`follow_slider_ends`); any other
            // class gives no number there, so it needs the childless branch.
            let detaches_slider_ends = old.kind().is_number()
                && !def.kind().is_number()
                && (def.kind() == Kind::Boolean || self.algorithm_dependents(id).next().is_none());
            // The input box itself accepts either numeric class. Keep
            // checking any other reader, even during journal replay.
            if def.kind() != old.kind()
                && !scalar_slider
                && self.children(id).any(|child| {
                    let numeric_box = input_kind(old.kind()) == Kind::Number
                        && input_kind(def.kind()) == Kind::Number
                        && self.symbolic_mode(child)
                        && self.input_box_link(child) == Some(id);
                    // A free slider only listens to the number at its end
                    // (GeoNumeric.minMaxListeners). It keeps the value of
                    // that end when the number becomes an object of a class
                    // that is no number, see `freeze_slider_ends`. Every
                    // other reader is still checked here.
                    let frozen_end = detaches_slider_ends
                        && self.is_free_scalar(child)
                        && self.slider_bound_parents(child).any(|end| end == id);
                    !numeric_box && !frozen_end && !self.is_flexible_cell_dependency(child, id)
                })
            {
                return Err(refuse("a dependent object requires the original kind"));
            }
            let mut remaining = MAX_REDEFINITION_EDGES;
            let mut pending = vec![new];
            let mut seen = BTreeSet::new();
            while let Some(owner) = pending.pop() {
                for parent in self.reads(owner) {
                    remaining = remaining.checked_sub(1).ok_or_else(|| {
                        refuse("the dependency graph exceeds the redefinition budget")
                    })?;
                    if old_reads.contains_key(&parent) {
                        return Err(refuse("a replacement cannot introduce a dependency cycle"));
                    }
                    if parent.0 >= checkpoint.len && parent.0 < self.len() && seen.insert(parent) {
                        pending.push(parent);
                    }
                }
            }
            // Read the prospective definitions before committing. Reordering
            // must account for new indirect reads as well as the replacement's
            // own inputs, so a rejected cycle leaves the live graph intact.
            self.defs[id.0] = def;
            let old_parsed = self.parsed_inputs.remove(&id);
            if let Some(inputs) = self.parsed_inputs.get(&new).cloned() {
                self.parsed_inputs.insert(id, inputs);
            }
            match new_bounds {
                Some(bounds) => self.saved_slider_bounds.insert(id, bounds),
                None => self.saved_slider_bounds.remove(&id),
            };
            let changed: BTreeMap<_, _> = old_reads
                .iter()
                .filter_map(|(&child, old_reads)| {
                    let mut parents = self.reads(child);
                    parents.sort_unstable();
                    parents.dedup();
                    (parents != *old_reads).then_some((child, parents))
                })
                .collect();
            self.defs[id.0] = old;
            self.parsed_inputs.remove(&id);
            if let Some(inputs) = old_parsed {
                self.parsed_inputs.insert(id, inputs);
            }
            match old_bounds {
                Some(bounds) => self.saved_slider_bounds.insert(id, bounds),
                None => self.saved_slider_bounds.remove(&id),
            };
            let order = changed
                .iter()
                .any(|(&child, parents)| {
                    parents
                        .iter()
                        .any(|&parent| self.dependency_needs_reorder(parent, child))
                })
                .then(|| self.replacement_order(&changed, &locus_inputs, new.0))
                .transpose()
                .map_err(refuse)?;
            Ok((new, def, new_bounds, changed, order))
        })();
        self.replacement_target = None;

        let (new, mut def, bounds, changed, order) = match replacement {
            Ok(staged) => staged,
            Err(error) => {
                self.discard_since(checkpoint);
                if let Some(scripts) = scripts {
                    self.object_scripts.insert(label.clone(), scripts);
                }
                self.by_label.insert(label, id);
                return Err(error);
            }
        };
        // Read while the old object still has its value.
        let lost_ends = if old.kind() == def.kind() {
            Vec::new()
        } else {
            self.slider_ends_losing(id, def.kind())
        };
        // Construction.replace (112919f) only takes the branch that removes
        // the old object and adds the new one under its name when
        // `!oldGeo.hasChildren()`, and hasChildren counts algorithms alone:
        // a slider registered in minMaxListeners is none, and a GeoBoolean
        // end registers nothing. With an algorithm child (the `k + 10` of
        // `Slider(k, k + 10)`) the construction is built again from XML that
        // still names the object, so the ends follow its new class. Read
        // before the edges of the old definition change.
        let detach_ends = !lost_ends.is_empty() && self.algorithm_dependents(id).next().is_none();
        let from_formula = !old.is_free() && old.kind().is_number() && def.free_scalar().is_some();
        let formula_step = from_formula.then(|| self.fixed_slider_step(id)).flatten();
        let inherited = if bounds.is_none() {
            self.scalar_style_before_replacement(id, def)
        } else {
            None
        };
        // `Construction.replace` installs the new object in the old label's
        // place: a slider that is redefined without bounds loses them.
        if (bounds.is_none() || from_formula)
            && (self.saved_slider_bounds.contains_key(&id)
                || self
                    .sliders
                    .binary_search_by_key(&id.0, |&(owner, ..)| owner)
                    .is_ok())
        {
            self.forget_slider(id);
        } else if let Some(options) = self.slider_animation_options.get_mut(&id) {
            options.inherited = None;
        }

        if matches!((old, def), (Def::Turtle, Def::Turtle)) {
            // the same definition: the turtle stays as it is
            self.discard_since(checkpoint);
            if let Some(scripts) = scripts {
                self.object_scripts.insert(label.clone(), scripts);
            }
            self.by_label.insert(label, id);
            return Ok(Some(id));
        }
        let turtle = self.turtles.remove(&new);
        let turtle_animation = self.animations.get(&new).copied();
        let image = self.images.instances.remove(&new);
        let parsed = self.parsed_inputs.get(&new).cloned();

        let same_definition = expr::same_definition(self, old, def);
        let rebuilds_construction =
            !same_definition && self.replacement_rebuilds_construction(id, new, def);
        let rebuilds = rebuilds_construction && !self.inequality_helpers.outputs().is_empty();
        // Typing new coordinates still moves an independent point. Its
        // symbolic definition stays free, as it does during a drag.
        let refresh_proofs = !same_definition
            && !matches!((old, def), (Def::FreePoint { .. }, Def::FreePoint { .. }));

        let slider_options = self.slider_animation_options.remove(&new);
        // A dependent list is replaced by a new algorithm. Only two
        // independent lists use GeoList.set in place.
        if self.is_independent_list(id)
            && self.is_independent_list(new)
            && self.list_type(new).is_none()
        {
            if let Some(kind) = self.list_type(id) {
                self.read_list_type(new, kind);
            }
        }
        let mut value = self.stored_value(new);
        let retained_transform = match old {
            Def::Expr(d) if same_definition && expr::has_transform_outputs(self, d) => {
                def = old;
                value = self.stored_value(id);
                Some(d)
            }
            _ => None,
        };
        if bounds.is_some()
            && matches!(
                (old, def),
                (Def::Number(_), _) | (Def::Angle(_), Def::Angle(_))
            )
        {
            def = old;
            value = self.values[id.0];
        }
        let hint = self.hints[new.0];
        let path = self.path_state(new);
        let hidden_normal = self.hidden_bisector_normals.remove(&new.0);
        let closest_angle = self.closest_path_parameters.remove(&new.0);
        let text_box = self.text_boxes.remove(&new.0);
        let locus = matches!(def, Def::Locus(LocusDef::Numeric(_)))
            .then(|| self.locus(new).cloned())
            .flatten();
        let mut source = self.remove_construction_source(new);
        self.replace_tool_look(new, id);
        self.replace_tool_instance(new, id);
        match self.tool_runs.remove(&new) {
            Some(_) => self.tool_runs.insert(id, [id].into()),
            None => self.tool_runs.remove(&id),
        };
        if matches!(old, Def::Number(_))
            && matches!(def, Def::Expr(d) if d.kind() == Kind::Number && expr::undefined_literal(self, d))
        {
            def = Def::Number(f64::NAN);
            source = Some("?".into());
        }
        // `Construction.replace` keeps the algorithm of an object that is
        // redefined with the definition it has.
        if same_definition {
            expr::keep_distributions(self, old, def);
        }
        let own = match (same_definition, def) {
            (true, Def::Expr(d)) => Some(d),
            _ => None,
        };
        let decimal = expr::free_decimal(self, new).cloned();
        let fraction = expr::free_fraction(self, new);
        let was_parametric = self.is_parametric_line(id);
        let is_parametric = self.is_parametric_line(new);
        let equation = match (old, def) {
            (Def::Equation(old), Def::Equation(staged)) => {
                let conic = self.conic(new);
                // a copy: the discard finds the edges to remove in the record
                let record = self.equations[staged.index as usize].1.clone();
                def = Def::Equation(old);
                Some((old.index as usize, record, conic))
            }
            (_, Def::Equation(staged)) if is_parametric => {
                // A former point has no equation index. Keep all other
                // indices stable and reuse this owner's old record if
                // the input switched between types more than once.
                let record = self.equations[staged.index as usize].1.clone();
                let index = self
                    .equations
                    .iter()
                    .position(|(owner, _)| *owner == id.0)
                    .unwrap_or(staged.index as usize);
                def = Def::Equation(EquationDef {
                    index: index as u32,
                    ..staged
                });
                Some((index, record, None))
            }
            _ => None,
        };
        let mut kept = self.checkpoint();
        kept.len = new.0;
        kept.step = checkpoint.step;
        kept.protocol = checkpoint.protocol;
        self.discard_since(kept);
        if let Some(scripts) = scripts {
            self.object_scripts.insert(label.clone(), scripts);
        }
        self.by_label.insert(label, id);

        if let Some((index, record, conic)) = equation {
            if index == self.equations.len() {
                self.equations.push((id.0, record));
            } else {
                self.equations[index].1 = record;
            }
            if let Some(conic) = conic {
                let slot = self.conic_slot(id.0).expect("a typed conic has a record");
                self.conics[slot].1 = conic;
            }
        }
        let slot = self.paths.partition_point(|(owner, _)| *owner < id.0);
        if self
            .paths
            .get(slot)
            .is_some_and(|(owner, _)| *owner == id.0)
        {
            self.paths.remove(slot);
        }
        if let Some(path) = path {
            self.paths.insert(slot, (id.0, path));
        }
        match (
            self.free_booleans.binary_search(&id),
            matches!(def, Def::Boolean(_)),
        ) {
            (Ok(index), false) => {
                self.free_booleans.remove(index);
            }
            (Err(index), true) => self.free_booleans.insert(index, id),
            _ => {}
        }
        // a redefined object is a new circle without a record
        self.forget_circle_record(id.0);
        self.hidden_bisector_normals.remove(&id.0);
        if let Some(normal) = hidden_normal {
            self.hidden_bisector_normals.insert(id.0, normal);
        }
        self.closest_path_parameters.remove(&id.0);
        if let Some(angle) = closest_angle {
            self.closest_path_parameters.insert(id.0, angle);
        }
        self.text_boxes.remove(&id.0);
        if let Some(drawn) = text_box {
            self.text_boxes.insert(id.0, drawn);
        }
        if matches!(old, Def::Turtle) {
            self.turtles.remove(&id);
            self.animations.remove(&id);
        }
        if let Some(image) = image {
            self.images.instances.insert(id, image);
        }
        if let Some(turtle) = turtle {
            self.turtles.insert(id, turtle);
            match turtle_animation {
                Some(animation) => self.animations.insert(id, animation),
                None => self.animations.remove(&id),
            };
        }
        self.defs[id.0] = def;
        self.undrawn_starts.remove(&id);
        let typed_vector = matches!(
            (old, def),
            (
                Def::Vector(VectorDef::Free { .. }),
                Def::Vector(VectorDef::Free { .. })
            )
        );
        if old.kind() == Kind::Vector && !same_definition && !typed_vector {
            self.drop_start_point(id);
        }
        if is_parametric && !was_parametric {
            // A typed equation keeps its chosen display form, as does
            // a constructed line whose default is implicit. Record that
            // default explicitly before writing a parametric expression.
            if old.kind() == Kind::Line {
                self.equation_forms
                    .entry(id)
                    .or_insert((EquationForm::Implicit, 0));
            } else {
                self.equation_forms.insert(id, (EquationForm::User, 0));
            }
        } else if was_parametric && def.kind() != Kind::Line {
            self.equation_forms.remove(&id);
        }
        self.function_values.remove(&id);
        self.cas_symbols.remove(&id);
        self.cas_nan.remove(&id);
        self.record_cell_lookup(id, def);
        self.parsed_inputs.remove(&id);
        if let Some(inputs) = parsed {
            self.parsed_inputs.insert(id, inputs);
        }
        self.values[id.0] = self.store_point_coordinates(id.0, value);
        self.list_paths.mark_seen(id.0);
        if let Some(locus) = locus {
            self.update_locus(id.0, |_| locus);
        }
        self.hints[id.0] = hint;
        // The flag belongs to a limited path: a replacement of another kind
        // drops it, one of a limited path keeps it, as the reference keeps
        // the object it belongs to.
        if !def.kind().is_limited_path() {
            self.outlying_intersections.remove(&id);
        }
        expr::refresh_armed(self, id);
        let requires_replay = if let Some(bounds) = bounds {
            if from_formula {
                // A fresh object keeps the newly entered endpoints,
                // including the definitions of anonymous angles.
                self.saved_slider_bounds.insert(id, bounds);
                false
            } else {
                let old_max = self.slider_upper_bound(id);
                self.install_redefined_slider_bounds(id, bounds, old_max)
            }
        } else {
            false
        };
        for (child, new) in changed {
            let old = &old_reads[&child];
            for &parent in old {
                if new.binary_search(&parent).is_err() {
                    if let Some(children) = self.children.get_mut(parent.0) {
                        children.remove(child);
                    }
                }
            }
            for parent in new {
                if old.binary_search(&parent).is_err() {
                    if let Some(children) = self.children.get_mut(parent.0) {
                        children.insert(child);
                    }
                }
            }
        }
        // Before the children of the new object update: a slider that named
        // the old one at an end keeps that end and is not resolved again.
        // Without an algorithm child the end is detached; with one it names
        // the rebuilt object and the read resolves the interval again.
        let followed_sliders = if lost_ends.is_empty() {
            Vec::new()
        } else if detach_ends {
            self.freeze_slider_ends(id, lost_ends, old.kind() == Kind::Boolean);
            Vec::new()
        } else {
            self.follow_slider_ends(id, lost_ends)
        };
        expr::replace_free_decimal(self, id, decimal, fraction);
        self.remove_file_definition(id);
        self.remove_construction_source(id);
        if let Some(source) = source {
            self.remember_construction_source(id, &source);
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        if let Some(order) = order {
            if self.install_replacement_order(order) {
                self.refresh_circle_hints(&mut dirty);
            }
        }
        // A slider cut by an end that follows the new class: it and its
        // readers update with the redefinition.
        for owner in followed_sliders {
            dirty.insert(self.evaluation_rank(owner));
            for reader in self.children[owner.0].iter() {
                dirty.insert(self.evaluation_rank(reader));
            }
        }
        if from_formula && old.kind() != def.kind() {
            self.retype_readers(id, true);
        }
        if let Some(d) = retained_transform {
            self.update_expr(id.0, d);
        }
        if rebuilds_construction {
            self.discard_unlabelled_shuffles();
        }
        let mut transient = DirtySet::default();
        let clamped_slider =
            self.enqueue_updated_children(id, &mut dirty, true, Some(&mut transient));
        if transient.len != 0 {
            self.propagate_dirty_with(transient, 0, Propagation::SliderTransient);
        }
        for child in old_reads.keys().copied() {
            if matches!(
                self.def(child),
                Def::Locus(LocusDef::Path { .. } | LocusDef::Slider { .. })
            ) {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        // Assignments and childless replacements keep the existing
        // construction, including retained geometry outside the edit.
        let rebuild_records = rebuilds_construction;
        let rebuild_list = rebuild_records && old.kind() == Kind::List && def.kind() == Kind::List;
        if rebuild_records {
            self.reload_turtles();
            if !sets_constants {
                self.renew_splines(&mut dirty);
            }
            for i in 0..self.len() {
                if let Def::Expr(d) = self.defs[i] {
                    let lists = expr::reset_list_records(self, d);
                    self.clear_retained_functions(Id(i), d, &mut dirty);
                    let transforms = expr::reset_transform_outputs(self, d);
                    let distributions = expr::reset_distributions(self, d);
                    let random = rebuild_list && expr::restart_random_draws(self, d);
                    if lists || transforms || distributions || random {
                        dirty.insert(self.evaluation_rank(Id(i)));
                    }
                }
            }
            for &i in self
                .circle_records
                .iter()
                .map(|(i, _)| i)
                .chain(self.conics.iter().map(|(i, _)| i))
                .chain(self.arcs.iter().map(|(i, _)| i))
            {
                dirty.insert(self.evaluation_rank(Id(i)));
            }
            // every drawable is made anew
            let mut boxes = std::mem::take(&mut self.text_boxes);
            boxes.retain(|&i, _| {
                let corner = self.has_text_corner(Id(i));
                if corner {
                    dirty.insert(self.evaluation_rank(Id(i)));
                }
                !corner
            });
            self.text_boxes = boxes;
        }
        // Childless replacement keeps the reference's existing proof helpers.
        if rebuilds_construction {
            self.proof_intersections = Default::default();
        }
        self.rebuild_self_circle_updates();
        // An assignment in place updates the cascade of the object.
        let mut from = 0;
        let cascade = !rebuild_records
            && self.enqueue_armed_distributions(
                std::slice::from_ref(&id),
                own,
                &mut dirty,
                &mut from,
            );
        let cascade_of_edit = !rebuild_records || sets_constants;
        if cascade_of_edit {
            self.enqueue_unsettled(std::slice::from_ref(&id), &mut dirty, &mut from);
        }
        let refresh = if rebuilds {
            // Restart independent vertex algorithms without refreshing the
            // definitions of their descendants as if those definitions changed.
            let refresh = DefinitionRefresh::Selected(dirty.clone());
            self.restart_inequality_vertices(&mut dirty);
            refresh
        } else {
            DefinitionRefresh::All
        };
        self.cascade_of_edit = cascade_of_edit;
        self.propagate_dirty_with(
            dirty,
            0,
            Propagation::Redefinition {
                refresh,
                rebuild_records,
                refresh_proofs,
            },
        );
        if cascade {
            expr::set_distribution_cascade(self, None, None);
        }
        if rebuilds {
            self.inequality_helpers.pending.clear();
        }
        // `Construction.replace` reads the whole file again: every proof
        // is decided anew, in order, also the ones the edit does not reach
        if rebuild_records {
            self.decide_proofs_again();
        }
        if rebuild_list {
            // A list replaced in the construction XML makes fresh random
            // algorithms on load, then the document updates them again.
            self.redraw_random_numbers();
        }
        if bounds.is_some() {
            self.remember_slider_slot(id);
            let mut options = slider_options.unwrap_or_default();
            if from_formula {
                // setVisualStyle takes the original object's increment.
                // A new angle keeps the numeric automatic flag until the
                // next XML read, which reinstates its one-degree default.
                let angle = def.kind() == Kind::Angle;
                let step = formula_step.or_else(|| {
                    (!angle || rebuilds_construction).then_some(std::f64::consts::PI / 180.0)
                });
                options.args[0] = step.map(|step| step.to_string());
                options.automatic = step.is_none();
                self.slider_animation_options.insert(id, options);
            } else {
                self.copy_redefined_slider_animation(id, options);
            }
        } else if let Some(style) = inherited.filter(|_| !rebuilds_construction) {
            self.slider_animation_options
                .entry(id)
                .or_default()
                .inherited = Some(style);
        }
        self.notify_formula_sliders(id);
        self.last_update_requires_replay |= requires_replay || clamped_slider;
        // A checkpoint cannot restore a changed definition.
        self.invalidate_checkpoints();
        Ok(Some(id))
    }

    /// Whether `def` is the single output of `Point({x, y})` on an anonymous
    /// literal list made at index `from` or later: the list is hidden, reads
    /// no object (so nothing can change it afterwards) and has one coordinate
    /// row, hence the command has no other output.
    fn is_literal_list_point(&self, def: Def, from: usize) -> bool {
        let Def::Point(PointDef::Coordinates { list, slot: 0 }) = def else {
            return false;
        };
        list.0 >= from
            && self.exists(list)
            && self.label(list).starts_with('\0')
            && self.kind(list) == Kind::List
            && self.reads(list).is_empty()
            && expr::coordinate_rows(self, list).is_some_and(|rows| rows.len() == 1)
    }

    /// For a changed definition, Construction.replace skips the XML rebuild
    /// for compatible edits on constant inputs and objects without dependents.
    /// AlgebraProcessor updates independent values in place. `new` is the
    /// object that `replacement` was made as.
    fn replacement_rebuilds_construction(&self, id: Id, new: Id, replacement: Def) -> bool {
        if self.children[id.0].is_empty() {
            return false;
        }
        let old = self.def(id);
        let independent = |def| expr::independent_definition(self, def);
        if old.kind() == replacement.kind() && independent(old) && independent(replacement) {
            return false;
        }
        // a list literal of points reads the points it made
        if self.is_independent_list(id) && self.is_independent_list(new) {
            return false;
        }
        if let (
            Def::Path(PathDef::OnParam { path, param }),
            Def::Path(PathDef::OnParam {
                path: new_path,
                param: new_param,
            }),
        ) = (old, replacement)
        {
            if path != new_path {
                return true;
            }
            let anonymous = |id| self.label(id).starts_with('\0');
            // The command's XML shows the definition of an anonymous input.
            // Its freshly allocated slot does not change that definition.
            return !(anonymous(param)
                && anonymous(new_param)
                && (expr::same_definition(self, self.def(param), self.def(new_param))
                    || (independent(self.def(param)) && independent(self.def(new_param)))));
        }
        true
    }

    fn refresh_circle_hints(&mut self, dirty: &mut DirtySet) {
        let mut first_points = HashMap::new();
        for i in 0..self.len() {
            let Def::IntersectCircles { c1, c2, .. } = self.defs[i] else {
                continue;
            };
            if c1 != c2 {
                continue;
            }
            let rank = self.evaluation_rank(Id(i));
            // One scan per circle, over edges already bounded by the reorder.
            let point = *first_points
                .entry(c1)
                .or_insert_with(|| algo::intersect::first_point_on(self, c1));
            let hint = algo::intersect::point_hint(
                point.filter(|&point| self.evaluation_rank(point) < rank),
            );
            if hint == self.hints[i] {
                continue;
            }
            let old = self.reads(Id(i));
            self.hints[i] = hint;
            let new = self.reads(Id(i));
            for parent in old.into_iter().filter(|parent| !new.contains(parent)) {
                self.children[parent.0].remove(Id(i));
            }
            for parent in new {
                if let Some(children) = self.children.get_mut(parent.0) {
                    children.insert(Id(i));
                }
            }
            dirty.insert(rank);
        }
    }

    /// Loci watch free inputs during edits. Redefinition also needs the
    /// point and driver they sample, which define which inputs to watch.
    fn locus_order_inputs(&self) -> Result<BTreeMap<Id, Vec<Id>>, &'static str> {
        if self.loci.len() > MAX_REDEFINITION_EDGES / 2 {
            return Err("the loci exceed the redefinition budget");
        }
        let mut inputs = BTreeMap::<_, Vec<_>>::new();
        for &(i, _) in &self.loci {
            if let Def::Locus(
                LocusDef::Path {
                    point,
                    mover: driver,
                }
                | LocusDef::Slider {
                    point,
                    slider: driver,
                },
            ) = self.defs[i]
            {
                inputs.entry(point).or_default().push(Id(i));
                inputs.entry(driver).or_default().push(Id(i));
            }
        }
        Ok(inputs)
    }

    fn replacement_dependents(
        &self,
        start: Id,
        locus_inputs: &BTreeMap<Id, Vec<Id>>,
    ) -> Result<BTreeSet<Id>, &'static str> {
        let mut remaining = MAX_REDEFINITION_EDGES;
        let mut pending = vec![start];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            for child in self
                .children(id)
                .chain(locus_inputs.get(&id).into_iter().flatten().copied())
            {
                remaining = remaining
                    .checked_sub(1)
                    .ok_or("the dependent objects exceed the redefinition budget")?;
                if seen.insert(child) {
                    pending.push(child);
                }
            }
        }
        Ok(seen)
    }

    fn dependency_needs_reorder(&self, parent: Id, child: Id) -> bool {
        axis::get(parent).is_none()
            && (self.evaluation_rank(parent) >= self.evaluation_rank(child)
                || self.proof_rank(parent) >= self.proof_rank(child))
    }

    fn install_replacement_order(&mut self, order: ReplacementOrder) -> bool {
        // The order may have been staged for fewer objects than exist now
        // (`redefine` stages it before the detached slider ends make their
        // hidden constants). Those later objects read nothing older that
        // was reordered, so they keep their index as rank. The graph and
        // the cycle checks that produced `order` are unchanged.
        let len = self.len();
        self.proof_order = order.proof;
        self.proof_order.cover(len);
        let Some(evaluation) = order.evaluation else {
            return false;
        };
        self.evaluation_order = evaluation;
        self.evaluation_order.cover(len);
        true
    }

    /// Prepares a replacement's orders before any existing object is changed.
    fn replacement_order(
        &self,
        changed: &BTreeMap<Id, Vec<Id>>,
        locus_inputs: &BTreeMap<Id, Vec<Id>>,
        len: usize,
    ) -> Result<ReplacementOrder, &'static str> {
        const MAX_OBJECTS: usize = 250_000;
        if len > MAX_OBJECTS {
            return Err("the dependency graph exceeds the redefinition budget");
        }
        let mut added = vec![Vec::new(); len];
        let mut remaining = MAX_REDEFINITION_EDGES;
        for (&child, parents) in changed {
            for parent in parents {
                if let Some(children) = added.get_mut(parent.0) {
                    remaining = remaining
                        .checked_sub(1)
                        .ok_or("the dependency graph exceeds the redefinition budget")?;
                    children.push(child);
                }
            }
        }
        let successors = |i: usize| {
            self.children[i]
                .iter()
                .filter(|child| child.0 < len && !changed.contains_key(child))
                .chain(locus_inputs.get(&Id(i)).into_iter().flatten().copied())
                .chain(added[i].iter().copied())
        };
        let mut remaining = MAX_REDEFINITION_EDGES;
        let proof_ids = (0..self.len())
            .map(|rank| self.proof_order.ids.get(rank).copied().unwrap_or(rank))
            .filter(|&i| i < len);
        let mut predecessors = vec![Vec::new(); len];
        for i in proof_ids.clone().rev() {
            for child in successors(i) {
                remaining = remaining
                    .checked_sub(1)
                    .ok_or("the dependency graph exceeds the redefinition budget")?;
                predecessors[child.0].push(i);
            }
        }

        // Keep the numeric update order used by stateful algorithms.
        let needs_evaluation_order = changed.iter().any(|(&child, parents)| {
            parents.iter().any(|&parent| {
                axis::get(parent).is_none()
                    && self.evaluation_rank(parent) >= self.evaluation_rank(child)
            })
        });
        let evaluation = if needs_evaluation_order {
            let mut indegree: Vec<_> = predecessors.iter().map(Vec::len).collect();
            let mut ready: BinaryHeap<_> = (0..len)
                .filter(|&i| indegree[i] == 0)
                .map(Reverse)
                .collect();
            let mut ids = Vec::with_capacity(len);
            let mut ranks = vec![0; len];
            while let Some(Reverse(i)) = ready.pop() {
                ranks[i] = ids.len();
                ids.push(i);
                for child in successors(i) {
                    indegree[child.0] -= 1;
                    if indegree[child.0] == 0 {
                        ready.push(Reverse(child.0));
                    }
                }
            }
            if ids.len() != len {
                return Err("a replacement cannot introduce a dependency cycle");
            }
            Some(EvaluationOrder { ids, ranks })
        } else {
            None
        };

        // Visit the previous construction order, moving a new prerequisite
        // ahead of its first reader. An unrelated ready object keeps its
        // position relative to that reader.
        const UNSEEN: usize = usize::MAX;
        const VISITING: usize = usize::MAX - 1;
        let mut ids = Vec::with_capacity(len);
        let mut ranks = vec![UNSEEN; len];
        let mut pending = Vec::new();
        for i in proof_ids {
            pending.push((i, false));
            while let Some((i, returning)) = pending.pop() {
                if returning {
                    ranks[i] = ids.len();
                    ids.push(i);
                    continue;
                }
                match ranks[i] {
                    VISITING => return Err("a replacement cannot introduce a dependency cycle"),
                    UNSEEN => {
                        ranks[i] = VISITING;
                        pending.push((i, true));
                        pending.extend(predecessors[i].iter().map(|&parent| (parent, false)));
                    }
                    _ => {}
                }
            }
        }
        Ok(ReplacementOrder {
            evaluation,
            proof: EvaluationOrder { ids, ranks },
        })
    }

    pub(crate) fn proof_rank(&self, id: Id) -> usize {
        self.proof_order.ranks.get(id.0).copied().unwrap_or(id.0)
    }

    /// The position of an object in dependency order.
    pub fn evaluation_rank(&self, id: Id) -> usize {
        self.evaluation_order
            .ranks
            .get(id.0)
            .copied()
            .unwrap_or(id.0)
    }

    pub(crate) fn evaluation_id(&self, rank: usize) -> usize {
        self.evaluation_order.ids.get(rank).copied().unwrap_or(rank)
    }

    pub(crate) fn predecessor_storage_len(&self, id: Id) -> usize {
        if self.evaluation_order.ids.is_empty() && self.replacement_target.is_none() {
            id.0 + 1
        } else {
            self.len()
        }
    }

    /// Every object `def` reads: its parents, the objects its rule also
    /// reads (for example the line an intersection was prepared with), and
    /// its list. An object may appear more than once.
    pub(crate) fn read_ids(&self, def: &Def) -> Vec<Id> {
        if let Def::Locus(d) = *def {
            return locus::reads(self, d);
        }
        let mut ids = algo::intersect::hidden_parents(self, def);
        ids.extend(algo::path::hidden_parents(self, def));
        ids.extend(algo::vector::hidden_parents(self, def));
        ids.extend(algo::predicate::hidden_parents(self, def));
        ids.extend(algo::polygon::hidden_parents(self, def));
        ids.extend(algo::measure::hidden_parents(self, def));
        if let Def::Point(point) = *def {
            ids.extend_from_slice(point.hidden_parents(self));
        }
        ids.extend(angle::hidden_parents(self, def));
        ids.extend(expr::parents(self, def));
        if let Def::Equation(d) = *def {
            ids.extend(expr::equation::parents(self, d));
        }
        if let Def::ImplicitCurve(index) = *def {
            ids.extend(expr::equation::implicit::parents(self, index));
        }
        ids.extend_from_slice(def.parents().as_slice());
        if let Some(list) = def.list() {
            ids.extend_from_slice(self.list(list));
        }
        if let Def::Optimize(d) = *def {
            if let Some(watched) = d.watched() {
                ids.extend_from_slice(self.list(watched));
            }
        }
        ids
    }

    /// Adds an object and computes its value.
    pub fn add(&mut self, label: &str, def: Def) -> Result<Id, Error> {
        self.add_with_path_state(label, def, None, None)
    }

    /// Adds another output of the object `owner`: the same value as
    /// [`Construction::add`], but the protocol counts it with its owner's
    /// construction element instead of opening one of its own.
    pub(crate) fn add_output(&mut self, label: &str, def: Def, owner: Id) -> Result<Id, Error> {
        let id = self.add_with_path_state(label, def, None, Some(owner))?;
        if let Def::Polygon(PolygonDef::RegularVertex { k, .. }) = def {
            self.regular_vertices.insert((owner, k), id);
        }
        Ok(id)
    }

    pub(crate) fn regular_vertex_output(&self, owner: Id, k: u32) -> Option<Id> {
        if let Some(id) = self.regular_vertices.get(&(owner, k)) {
            return Some(*id);
        }
        // A construction rebuilt from definitions registers no outputs. There
        // the vertex objects still follow their polygon in creation order.
        let Def::Polygon(PolygonDef::Regular { a, b, n }) = self.def(owner) else {
            return None;
        };
        let id = Id(owner.0.checked_add(k.checked_sub(2)? as usize)? + 1);
        (id.0 < self.len()
            && matches!(
                self.def(id),
                Def::Polygon(PolygonDef::RegularVertex { a: va, b: vb, n: vn, k: vk })
                    if va == a && vb == b && vn == n && vk == k
            ))
        .then_some(id)
    }

    /// `GeoElement.remove` of an output that its command no longer shows
    /// (`AlgoRoots.initPoints`): the object stays in the construction but
    /// loses its label, which a later object can take. Refused for an
    /// object that is already unlabelled or that other objects read.
    pub(crate) fn free_output_label(&mut self, id: Id) -> bool {
        self.free_label_as(id, freed_label(id))
    }

    /// [`Self::free_output_label`] for the first output of a command, which
    /// the slot lines of the journal name: it keeps the label it had in its
    /// hidden label (see [`Self::freed_owner`]). Refused while another freed
    /// first output keeps the same label.
    pub(crate) fn free_owner_label(&mut self, id: Id) -> bool {
        let Some(label) = self.labels.get(id.0) else {
            return false;
        };
        let freed = freed_owner_label(label);
        !self.by_label.contains_key(&freed) && self.free_label_as(id, freed)
    }

    /// Gives the objects a line has just made the labels `labels`, which
    /// must be free or the labels of these objects. No definition of the
    /// construction names them yet.
    pub(crate) fn relabel_new(&mut self, ids: &[Id], labels: &[&str]) -> Result<(), Error> {
        for label in labels {
            let owner = self.definition_owner(label);
            let taken = owner.is_some_and(|id| !ids.contains(&id));
            // The line can have made one of them in that cell.
            let cell = owner.is_none() && crate::spreadsheet::Address::parse(label).is_some();
            if taken || cell {
                return Err(Error::DuplicateLabel((*label).to_string()));
            }
        }
        self.relabel_outputs(ids, labels);
        Ok(())
    }

    /// Gives new objects labels that are free.
    pub(crate) fn relabel_outputs(&mut self, ids: &[Id], labels: &[&str]) {
        let mut given_up = Vec::with_capacity(ids.len());
        for &id in ids {
            let old = std::mem::take(&mut self.labels[id.0]);
            self.by_label.remove(&old);
            given_up.push(old);
        }
        for (&id, &label) in ids.iter().zip(labels) {
            let label = label.to_owned();
            self.labels[id.0].clone_from(&label);
            if let Some(address) = crate::spreadsheet::Address::parse(&label) {
                self.spreadsheet_slots.entry(address).or_insert(id);
            }
            self.by_label.insert(label, id);
        }
        // a label given up lies below the start of its family's search
        let free = |label: &String| !label.starts_with('\0') && self.id(label).is_none();
        if given_up.iter().any(free) {
            self.label_hints
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }
    }

    fn free_label_as(&mut self, id: Id, freed: String) -> bool {
        let Some(label) = self.labels.get(id.0) else {
            return false;
        };
        if label.starts_with('\0') || self.has_dependents(id) {
            return false;
        }
        let old = std::mem::replace(&mut self.labels[id.0], freed.clone());
        self.by_label.remove(&old);
        if let Some(address) = crate::spreadsheet::Address::parse(&old) {
            self.spreadsheet_slots.remove(&address);
        }
        self.blank_cells.remove(&id);
        self.hidden_cells.remove(&id);
        self.shown_blank_cells.remove(&id);
        self.cell_inputs.remove(&id);
        self.object_scripts.remove(&old);
        self.by_label.insert(freed, id);
        // a freed label lies below the start of its family's search
        self.label_hints
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        true
    }

    /// The first output that [`Self::free_owner_label`] freed from `label`.
    pub(crate) fn freed_owner(&self, label: &str) -> Option<Id> {
        self.by_label.get(&freed_owner_label(label)).copied()
    }

    /// The label a first output had before [`Self::free_owner_label`].
    pub(crate) fn former_owner_label(&self, id: Id) -> Option<&str> {
        self.labels.get(id.0)?.strip_prefix(FREED_OWNER)
    }

    /// Whether other objects read `id`.
    pub fn has_dependents(&self, id: Id) -> bool {
        self.transient_slider_inputs.contains(&id)
            || self.children.get(id.0).is_some_and(|children| {
                if self.retired_speed_readers.is_empty() {
                    !children.is_empty()
                } else {
                    children
                        .iter()
                        .any(|child| !self.retired_speed_readers.contains(&child))
                }
            })
    }

    /// Gives the output `id` the free label `label`; the label it had is
    /// freed. Refused if `label` is taken or if other objects read `id`
    /// under a label it has.
    pub(crate) fn relabel_output(&mut self, id: Id, label: &str) -> Result<(), Error> {
        if label.is_empty() || label.starts_with('\0') {
            return Err(Error::EmptyLabel);
        }
        let old = self.label(id).to_owned();
        if old == label {
            return Ok(());
        }
        if self.definition_owner(label).is_some() {
            return Err(Error::DuplicateLabel(label.to_string()));
        }
        if !old.starts_with('\0') && !self.free_output_label(id) {
            return Err(Error::DuplicateLabel(old));
        }
        let label = label.to_owned();
        let hidden = std::mem::replace(&mut self.labels[id.0], label.clone());
        self.by_label.remove(&hidden);
        self.by_label.insert(label, id);
        Ok(())
    }

    /// Whether `id` is an output whose label [`Self::free_output_label`] or
    /// [`Self::free_owner_label`] freed.
    pub fn is_freed_output(&self, id: Id) -> bool {
        self.labels
            .get(id.0)
            .is_some_and(|label| *label == freed_label(id) || label.starts_with(FREED_OWNER))
    }

    fn add_with_path_state(
        &mut self,
        label: &str,
        def: Def,
        saved_path: Option<PathState>,
        owner: Option<Id>,
    ) -> Result<Id, Error> {
        if label.is_empty() {
            return Err(Error::EmptyLabel);
        }
        if self.definition_owner(label).is_some() {
            return Err(Error::DuplicateLabel(label.to_string()));
        }
        if let Some(axis) = axis::definition(def) {
            return Err(Error::DuplicateLabel(axis.label.to_string()));
        }
        self.check(&def)?;
        let mut def = algo::intersect::prepare(self, def);
        if let Def::Optimize(d) = def {
            def = Def::Optimize(d.attach(self)?);
        }

        if let Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) = def {
            self.unmeasured_paths.remove(&path);
        }
        let id = Id(self.defs.len());
        // compute reads the hint of the new object from `hints`
        self.hints.push(algo::intersect::hint(self, &def));
        let value = match def {
            Def::Point(PointDef::Coordinates { list, slot }) => {
                self.compute_point_row(list, slot, owner)
            }
            Def::Point(PointDef::Closest { path, point }) => {
                self.closest_point(id.0, path, point, false)
            }
            Def::Lines(LineDef::TangentPoint { .. } | LineDef::TangentLine { .. })
            | Def::ConicPart(
                ConicPartDef::TangentPoint { .. } | ConicPartDef::TangentLine { .. },
            ) => {
                self.add_tangent_output(id, TangentDef::of(def).expect("tangent definition"), owner)
            }
            Def::Expr(d) => match expr::initialize(self, id, d) {
                Ok(value) => value,
                Err(error) => {
                    self.hints.pop();
                    return Err(error);
                }
            },
            Def::IntersectCircles {
                c1,
                c2,
                which,
                special: Some(false),
            } if self.continuous() && c1 != c2 => self.indexed_circle_value(id.0, c1, c2, which),
            Def::IntersectConics(d) => {
                let mut state = self.create_conic_intersection(d);
                state.label_output(d);
                let value = state.value(d, self).unwrap_or(Value::Undefined);
                self.conic_intersections.push((id.0, state));
                value
            }
            Def::IntersectLineConic(d) => self.add_line_conic_output(id, d),
            Def::IntersectLineCircle { .. }
            | Def::ConicPart(ConicPartDef::IntersectLine { .. }) => {
                let d = LineConicDef::from_indexed(def).expect("indexed line/conic output");
                self.add_line_conic_output(id, d)
            }
            Def::GeneralConic(d) => {
                let data = d.record(self, &ConicData::new());
                self.conics.push((id.0, data));
                algo::general_conic::value(d.kind(), &data)
            }
            Def::Path(d) if d.has_state() => {
                let state = saved_path.unwrap_or_else(|| d.create(self));
                // `GeoPoint.setCoords`: the animation of the point goes on
                // from the parameter it was placed at
                if let Def::Path(PathDef::On { path }) = def {
                    self.remember_path_animation_value(id, path, &state);
                }
                self.paths.push((id.0, state));
                PathDef::value(&state)
            }
            Def::Arc(d) if d.has_record() => {
                let record = d.record(self, None);
                self.arcs.push((id.0, record));
                algo::arc::value(d.kind() == Kind::Sector, &record)
            }
            Def::Lines(LineDef::CommonTangent(d)) => {
                let (state, value) = d.create(self);
                self.common_tangents.push((id.0, state));
                value.unwrap_or(Value::Undefined)
            }
            Def::ImplicitCurve(index) => expr::equation::implicit::update(self, index),
            Def::Equation(d) => {
                let (value, record) = crate::expr::equation::initialize(self, d);
                if let Some(record) = record {
                    self.conics.push((id.0, record));
                }
                value
            }
            Def::Chart(d) => {
                let mut data = d.compute(self, Some(id));
                data.bump_revision();
                let value = data.value;
                self.charts.insert(id, data);
                value
            }
            Def::Prove(d) => self.record_proof(id, d),
            Def::Walk(d) => self.record_walk(id, d),
            Def::Conditional {
                args,
                kind: Kind::Segment,
            } => {
                let initial = self.conditional_segment_copy(args);
                let (value, carrier) = self.conditional_segment(args, initial);
                self.set_segment_carrier(id, carrier);
                value
            }
            Def::Locus(d) => {
                let driver = match d {
                    LocusDef::Path { mover, .. } => self
                        .register_locus_path(mover, id)
                        .map(|path| (path, mover)),
                    _ => None,
                };
                self.forget_locus_copy(id);
                self.analysis.take_copy_exception();
                let data = locus::record(self, d, id);
                if self.analysis.take_copy_exception().is_some() && self.new_line {
                    // `AlgoDispatcher.locusCheck` tries a slider first
                    self.refused_locus = Some(match d {
                        LocusDef::Slider { slider, .. } => {
                            format!("illegal argument `{}`", self.label(slider))
                        }
                        _ => "Please check your input".into(),
                    });
                }
                if let Some((path, mover)) = driver {
                    self.reproject_locus_driver(path, mover, id);
                }
                self.store_locus(id, data)
            }
            Def::Optimize(d) => {
                let d = algo::optimize::disabled(self, d).unwrap_or(d);
                def = Def::Optimize(d);
                self.record_optimizer(id, d, &mut Propagation::Live, &mut || true)
            }
            Def::Calculus(d) if d.has_record() => {
                let (value, record) = algo::calculus::initialize(self, &d);
                let record = self.fit_calculus_record(None, record);
                let value = capped(&d, &record, value);
                self.calculus.push((id.0, record));
                value
            }
            Def::Discrete(d) => self.store_locus(id, d.record(self, None)),
            Def::Vector(VectorDef::ApplyMatrix {
                matrix,
                src,
                kind: Kind::PenStroke,
            }) => self.update_attached_stroke(id, src, matrix),
            _ => self.compute(def, id.0),
        };
        if let Def::IntersectBoundary(intersection) = def {
            if let Some(saved) = intersection.with_root(value) {
                def = Def::IntersectBoundary(saved);
            }
        }
        if let Def::Point(PointDef::InequalityVertex { source, owner, .. }) = def {
            self.inequality_helpers.attach(source, owner, id);
        }
        // An object that is read twice is still one child.
        let mut parents = self.read_ids(&def);
        self.record_cell_lookup(id, def);
        if let Some(inputs) = self
            .parsed_input_candidates(id, def)
            .filter(|ids| !ids.is_empty())
        {
            parents.extend_from_slice(&inputs);
            self.parsed_inputs.insert(id, inputs);
        }
        parents.sort_unstable();
        parents.dedup();
        for parent in parents {
            if let Some(children) = self.children.get_mut(parent.0) {
                children.insert(id);
            }
        }
        if matches!(def, Def::Boolean(_)) {
            self.free_booleans.push(id);
        }
        if !value.is_defined() {
            if let Some(record) = algo::circle::invalid_record(self, def) {
                self.circle_records.push((id.0, record));
            }
        }
        self.defs.push(def);
        let value = self.store_point_coordinates(id.0, value);
        self.values.push(value);
        if matches!(def, Def::Optimize(_)) {
            self.optimizers.push(id);
        }
        if let Def::IntersectCircles { c1, c2, .. } = def {
            if c1 == c2 {
                self.self_circle_outputs.push(id);
                self.track_self_circle_update(c1, id);
            }
        }
        if def.kind() == Kind::Image {
            self.register_transformed_image(id, def);
        }
        self.labels.push(label.to_string());
        self.children.push(Children::default());
        for order in [&mut self.evaluation_order, &mut self.proof_order] {
            // Up to and including the new object: an order shorter than the
            // construction must not take `id` for an older object's slot.
            order.cover(id.0 + 1);
        }
        self.by_label.insert(label.to_string(), id);
        // The image of a limited path that keeps its type starts with the
        // outlying intersections of the original (`Transform.transform`).
        if let Some(source) = def.transform_source() {
            self.copy_outlying_intersections(source, id);
        }
        if let Some(address) = crate::spreadsheet::Address::parse(label) {
            self.spreadsheet_slots.entry(address).or_insert(id);
        }
        let element = if let Some(owner) = owner {
            self.output_entry(owner)
        } else if label.starts_with('\0')
            || self
                .replacement_target
                .is_some_and(|target| self.label(target) == label)
        {
            ProtocolEntry::Hidden
        } else {
            let index = self.step;
            self.elements.insert(index, id.0 as u32);
            self.step += 1;
            self.reindex_elements_from(self.step);
            ProtocolEntry::Element(index as u32)
        };
        self.element_of.push(element);
        let reads_step = matches!(def, Def::Measure(MeasureDef::ConstructionStep(_)));
        if reads_step {
            self.protocol.push(id.0);
        }
        if views::reads_view(self, &def)
            || matches!(def, Def::Expr(d) if expr::reads_view(self, d))
            || self.tool_reads_view(def)
        {
            self.view_readers.push(id.0);
        }
        if def.kind() == Kind::Text {
            self.place_text(id);
        }
        if reads_step || matches!(element, ProtocolEntry::Element(_)) {
            self.update_protocol();
        }
        Ok(id)
    }

    /// The step of the construction protocol (`Construction.getStep`).
    pub fn step(&self) -> i32 {
        self.step as i32 - 1
    }

    /// `CmdSetConstructionStep`: moves the protocol step, clamped to the
    /// construction, and recomputes the objects that read it. `Math.round`
    /// returns a long, so clamp before narrowing the index.
    pub fn set_construction_step(&mut self, value: f64) {
        let index = crate::expr::math::java_round(value - 1.0);
        if index < -1 {
            return;
        }
        let step = (index.min(self.elements.len() as i64 - 1) + 1) as usize;
        if step != self.step {
            self.step = step;
            self.update_protocol();
        }
    }

    /// The position of the construction element `id` belongs to
    /// (`GeoElement.getConstructionIndex`: its own for a free object, its
    /// algorithm's for a dependent one).
    pub(crate) fn element_of(&self, id: Id) -> i32 {
        match self.element_of.get(id.0) {
            Some(ProtocolEntry::Element(index)) => *index as i32,
            Some(ProtocolEntry::Output(owner)) => self.element_of(Id(*owner as usize)),
            _ => -1,
        }
    }

    /// The object whose command also made `id` (the polygon of a side or of
    /// a vertex it made), if `id` is such an output.
    pub fn output_owner(&self, id: Id) -> Option<Id> {
        match self.element_of.get(id.0) {
            Some(ProtocolEntry::Output(owner)) => Some(Id(*owner as usize)),
            _ => None,
        }
    }

    fn output_entry(&self, owner: Id) -> ProtocolEntry {
        match self.element_of[owner.0] {
            ProtocolEntry::Hidden => ProtocolEntry::Hidden,
            ProtocolEntry::Element(_) => ProtocolEntry::Output(owner.0 as u32),
            entry @ ProtocolEntry::Output(_) => entry,
        }
    }

    fn reindex_elements_from(&mut self, start: usize) {
        for (position, &id) in self.elements.iter().enumerate().skip(start) {
            self.element_of[id as usize] = ProtocolEntry::Element(position as u32);
        }
    }

    pub(crate) fn has_protocol_readers(&self) -> bool {
        !self.protocol.is_empty()
    }

    /// Recomputes the objects that read the construction step and whatever
    /// depends on them (`updateAllConstructionProtocolAlgorithms`).
    pub(crate) fn update_protocol(&mut self) {
        if self.protocol.is_empty() {
            return;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        self.queue_protocol_readers(&mut dirty);
        let history = self
            .protocol_history
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .upgrade();
        if let Some(history) = history {
            let mut frames = history.lock().unwrap_or_else(|e| e.into_inner());
            ProtocolFrame::merge_unused_tail(&mut frames);
            let frame = frames.last_mut().expect("active checkpoint");
            self.propagate_dirty_with(dirty, 0, Propagation::RecordProtocol(&mut frame.before));
        } else {
            self.propagate_dirty(dirty, 0);
        }
    }

    fn queue_protocol_readers(&self, dirty: &mut DirtySet) {
        for &i in &self.protocol {
            dirty.insert(self.evaluation_rank(Id(i)));
        }
    }

    fn restore_rigid_points(&mut self, len: usize) {
        let mut restored = BTreeMap::new();
        while self
            .rigid_replacements
            .last()
            .is_some_and(|record| record.polygon.0 >= len)
        {
            let record = self.rigid_replacements.pop().expect("replacement");
            let id = record.point;
            if id.0 >= len {
                continue;
            }
            for parent in self.reads(id) {
                if let Some(children) = self.children.get_mut(parent.0) {
                    children.remove(id);
                }
            }
            if let Some(slot) = self.path_slot(id.0) {
                self.paths.remove(slot);
            }
            self.defs[id.0] = record.definition;
            self.count_redefinition(id);
            if let Some(path) = record.path {
                let slot = self.paths.partition_point(|&(other, _)| other < id.0);
                self.paths.insert(slot, (id.0, path));
                self.values[id.0] = self.store_point_coordinates(id.0, PathDef::value(&path));
            }
            restored.insert(id, self.reads(id));
        }
        if restored.is_empty() {
            return;
        }
        if restored.iter().any(|(&id, parents)| {
            parents
                .iter()
                .any(|&parent| self.dependency_needs_reorder(parent, id))
        }) {
            let loci = self.locus_order_inputs().expect("restoring a valid graph");
            let order = self
                .replacement_order(&restored, &loci, self.len())
                .expect("restoring a valid graph");
            self.install_replacement_order(order);
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for (id, parents) in restored {
            for parent in parents {
                if let Some(children) = self.children.get_mut(parent.0) {
                    children.insert(id);
                }
            }
            dirty.insert(self.evaluation_rank(id));
            for child in self.children(id) {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        self.propagate_dirty(dirty, 0);
    }

    /// Installs rigid constraints on existing points after all outputs
    /// of the polygon have been validated and added.
    pub(crate) fn rigidify_points(
        &mut self,
        owner: Id,
        mut defs: Vec<(Id, Def)>,
    ) -> Result<(), &'static str> {
        let removal = self.plan_rigid_removal(owner, &defs)?;
        if defs.iter().any(|&(child, def)| {
            def.parents()
                .as_slice()
                .iter()
                .any(|&parent| self.dependency_needs_reorder(parent, child))
        }) {
            let changed = defs
                .iter()
                .map(|&(child, def)| (child, def.parents().as_slice().to_vec()))
                .collect();
            let loci = self.locus_order_inputs()?;
            // Both the replacement and its rollback must fit the reorder budget.
            let prior = defs.iter().map(|&(id, _)| (id, self.reads(id))).collect();
            self.replacement_order(&prior, &loci, self.len())?;
            let order = self.replacement_order(&changed, &loci, self.len())?;
            self.install_replacement_order(order);
        }
        defs.sort_unstable_by_key(|&(id, _)| self.evaluation_rank(id));
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for (id, def) in defs {
            let prior = self.defs[id.0];
            for parent in self.reads(id) {
                if let Some(children) = self.children.get_mut(parent.0) {
                    children.remove(id);
                }
            }
            let path = self.path_slot(id.0).map(|slot| self.paths.remove(slot).1);
            self.rigid_replacements.push(RigidReplacement {
                polygon: owner,
                point: id,
                definition: prior,
                path,
            });
            self.defs[id.0] = def;
            self.count_redefinition(id);
            for parent in def.parents().as_slice() {
                let children = &mut self.children[parent.0];
                children.insert(id);
            }
            if let Def::Path(path) = def {
                let slot = self.paths.partition_point(|&(other, _)| other < id.0);
                self.paths.insert(slot, (id.0, path.create(self)));
            }
            dirty.insert(self.evaluation_rank(id));
        }
        self.propagate_dirty(dirty, 0);
        self.remove_rigid_siblings(removal);
        Ok(())
    }

    /// The elements of the list object `id`; `None` when it is not a list
    /// or the list is undefined.
    pub fn elements(&self, id: Id) -> Option<expr::List<'_>> {
        expr::list(self, id)
    }

    /// Identifies the stored elements of a defined list for drawing caches.
    pub fn list_value_revision(&self, id: Id) -> Option<[u64; 2]> {
        if !matches!(self.value(id), Value::List { .. }) {
            return None;
        }
        match self.def(id) {
            Def::Expr(_) => expr::list_value_revision(self, id).map(|revision| [1, revision]),
            Def::Chart(_) => self.chart(id).map(|chart| [2, chart.revision()]),
            Def::Walk(_) => self.walk(id).map(|walk| [3, walk.revision]),
            Def::Prove(_) => self.proof(id).map(|proof| [1, proof.revision]),
            _ => None,
        }
    }

    /// The tree of the expression object `id`, owned, so that it can be added
    /// to another construction with [`Self::add_expression`]; `None` when
    /// `id` is not an expression object. Its [`Def::Expr`] cannot be used
    /// for that: the handle is valid only here (see [`expr`]). A free number
    /// that still has the exact decimal of the literal or constant
    /// expression it was made from is handed out too, with that decimal;
    /// [`Self::add`] makes a free number without one.
    pub fn expression(&self, id: Id) -> Option<expr::Expression> {
        expr::expression(self, id)
    }

    /// A free scalar may retain the input decimal or fraction even if
    /// its definition is not an expression tree. GeoNumeric.setValue
    /// clears both; the number then has only its current double.
    pub fn has_exact_scalar_definition(&self, id: Id) -> bool {
        self.is_free_scalar(id)
            && (expr::free_decimal(self, id).is_some() || expr::free_fraction(self, id).is_some())
    }

    /// Adds the expression `e` as `label`, checking its tree against this
    /// construction; see [`expr::Expression`].
    pub fn add_expression(&mut self, label: &str, e: &expr::Expression) -> Result<Id, Error> {
        expr::add_expression(self, label, e)
    }

    /// Stores `ids` as a list of parents and adds the object that `make`
    /// defines from its handle (see the [module docs](self)). When the object
    /// is rejected, the list is removed again and the error is returned.
    pub fn add_with_list(
        &mut self,
        label: &str,
        ids: &[Id],
        make: impl FnOnce(IdList) -> Def,
    ) -> Result<Id, Error> {
        let start = self.lists.len();
        let list = self.store_list(ids)?;
        let result = self.add(label, make(list));
        if result.is_err() {
            self.lists.truncate(start);
        }
        result
    }

    pub(crate) fn store_list(&mut self, ids: &[Id]) -> Result<IdList, Error> {
        let start = self.lists.len();
        let list = match (u32::try_from(start), u32::try_from(ids.len())) {
            (Ok(start), Ok(len)) if start.checked_add(len).is_some() => IdList { start, len },
            _ => return Err(Error::UnknownObject),
        };
        self.lists.extend_from_slice(ids);
        Ok(list)
    }

    /// The objects of a stored list. A handle that this construction did not
    /// give out reads as an empty list.
    pub fn list(&self, list: IdList) -> &[Id] {
        self.lists.get(list.range()).unwrap_or(&[])
    }

    /// The objects the definition of `id` takes as its inputs, in the order
    /// of the command: its parents, then its stored list (a polygon's
    /// vertices). An expression has none, and the objects a rule only reads
    /// on the side (such as the line an intersection was prepared with) are
    /// not inputs. An unknown id has none.
    pub fn inputs(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let def = self.defs.get(id.0);
        let parents = def.map_or_else(Parents::none, Def::parents);
        let list = def.and_then(Def::list).map_or(&[][..], |l| self.list(l));
        (0..parents.as_slice().len())
            .map(move |i| parents.as_slice()[i])
            .chain(list.iter().copied())
    }

    /// Checks that `list` was stored here and that every object in it exists
    /// and has one of the `expected` kinds.
    pub(crate) fn expect_list(&self, list: IdList, expected: &'static [Kind]) -> Result<(), Error> {
        let ids = self.lists.get(list.range()).ok_or(Error::UnknownObject)?;
        for &id in ids {
            self.expect(id, expected)?;
        }
        Ok(())
    }

    /// Moves a free point or a free vector and recomputes everything that
    /// depends on it. Returns how many dependent objects were recomputed.
    ///
    /// The count includes objects that read the moved object only in a case
    /// their current state does not take. For example, `Intersect(k, k, 1)`
    /// reads the first point on `k` by construction, but uses it only when
    /// its `special` flag is set; with the flag false, moving that point
    /// still recomputes the intersection, which does not change.
    pub fn move_point(&mut self, id: Id, x: f64, y: f64) -> Result<usize, Error> {
        self.reset_replay_flags();
        if let Some(axis) = axis::get(id) {
            return Err(Error::NotFree(axis.label.to_string()));
        }
        let def = self.defs.get(id.0).ok_or(Error::UnknownObject)?;
        if let Def::ToolOutput {
            invocation, output, ..
        } = *def
        {
            return self.move_tool_point(id, invocation, output, x, y);
        }
        if let Def::Path(
            d @ (PathDef::On { .. }
            | PathDef::InRegion { .. }
            | PathDef::RigidEndpoint { .. }
            | PathDef::RigidCopyEndpoint { .. }
            | PathDef::FixedEndpoint { .. }),
        ) = *def
        {
            return self.move_on_path(id, d, x, y);
        }
        self.undrawn_starts.remove(&id);
        // The value of a free point or vector is always its coordinates.
        let (def, new, old) = match *def {
            Def::FreePoint { x: ox, y: oy } => {
                (Def::FreePoint { x, y }, Value::Point { x, y }, (ox, oy))
            }
            Def::Vector(VectorDef::Free { x: ox, y: oy }) => (
                Def::Vector(VectorDef::Free { x, y }),
                Value::Vector { x, y },
                (ox, oy),
            ),
            _ => return Err(Error::NotFree(self.labels[id.0].clone())),
        };
        if !(x.is_finite() && y.is_finite()) {
            return Err(Error::NotFinite);
        }
        // Bit equality, as in `set_number`: `0` to `-0` is a change.
        let same = |a: f64, b: f64| a.to_bits() == b.to_bits();
        if same(old.0, x) && same(old.1, y) && !self.homogeneous_points.contains_key(&id.0) {
            // `GeoPoint.setCoords` runs `updateCascade` for the coordinates
            // the point has.
            return Ok(self.recompute_armed(std::slice::from_ref(&id)).unwrap_or(0));
        }
        self.remove_construction_source(id);
        self.cell_inputs.remove(&id);
        self.defs[id.0] = def;
        self.values[id.0] = self.store_point_coordinates(id.0, new);
        Ok(self.propagate(id))
    }

    /// Moves free points and free vectors together, recomputing their shared
    /// descendants once.
    pub fn move_points(&mut self, points: &[(Id, f64, f64)]) -> Result<usize, Error> {
        for &(id, x, y) in points {
            if let Some(axis) = axis::get(id) {
                return Err(Error::NotFree(axis.label.to_string()));
            }
            let def = self.defs.get(id.0).ok_or(Error::UnknownObject)?;
            if !matches!(
                def,
                Def::FreePoint { .. } | Def::Vector(VectorDef::Free { .. })
            ) {
                return Err(Error::NotFree(self.labels[id.0].clone()));
            }
            if !(x.is_finite() && y.is_finite()) {
                return Err(Error::NotFinite);
            }
        }

        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.defs.len());
        let mut first = self.defs.len();
        let mut unchanged = Vec::new();
        for &(id, x, y) in points {
            self.undrawn_starts.remove(&id);
            let (old_x, old_y, def, value) = match self.defs[id.0] {
                Def::FreePoint { x: old_x, y: old_y } => {
                    (old_x, old_y, Def::FreePoint { x, y }, Value::Point { x, y })
                }
                Def::Vector(VectorDef::Free { x: old_x, y: old_y }) => (
                    old_x,
                    old_y,
                    Def::Vector(VectorDef::Free { x, y }),
                    Value::Vector { x, y },
                ),
                _ => unreachable!("all points were validated before moving"),
            };
            if old_x.to_bits() == x.to_bits()
                && old_y.to_bits() == y.to_bits()
                && !self.homogeneous_points.contains_key(&id.0)
            {
                unchanged.push(id);
                continue;
            }
            self.remove_construction_source(id);
            self.cell_inputs.remove(&id);
            self.defs[id.0] = def;
            self.values[id.0] = self.store_point_coordinates(id.0, value);
            first = first.min(self.evaluation_rank(id));
            for child in self.children[id.0].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        // The points that stayed where they were run their cascade too.
        for &(id, ..) in points {
            if self.enqueue_below_moved_drivers(id, &mut dirty) {
                first = first.min(self.evaluation_rank(id));
            }
        }
        let cascade = self.enqueue_armed_distributions(&unchanged, None, &mut dirty, &mut first);
        let moved: Vec<Id> = points.iter().map(|&(id, ..)| id).collect();
        self.enqueue_unsettled(&moved, &mut dirty, &mut first);
        self.cascade_of_edit = true;
        let recomputed = self.propagate_dirty(dirty, first);
        if cascade {
            expr::set_distribution_cascade(self, None, None);
        }
        Ok(recomputed)
    }

    /// [`Self::move_point`] for a point made by `Point(path)`:
    /// `GeoPoint.setCoords`, which projects the point onto its path. A move
    /// to the point's own coordinates is not skipped: the projection can
    /// still change the state (the parameter kept for an undefined path, or
    /// the parameter of a point that sits off a path that changed shape).
    /// Only a move that leaves the state the same, bit for bit, recomputes
    /// nothing, because everything downstream reads only that state.
    fn move_on_path(&mut self, id: Id, d: PathDef, x: f64, y: f64) -> Result<usize, Error> {
        if x.is_nan()
            || y.is_nan()
            || (!matches!(d, PathDef::On { .. }) && !(x.is_finite() && y.is_finite()))
        {
            return Err(Error::NotFinite);
        }
        let slot = self.path_slot(id.0).ok_or(Error::UnknownObject)?;
        let Some(new) = d.moved(self, &self.paths[slot].1, x, y) else {
            return Err(Error::NotFree(self.labels[id.0].clone()));
        };
        let simplified = matches!(d, PathDef::On { path } if self.kind(path)==Kind::Function && expr::simplify_guard(self, path));
        if new.same(&self.paths[slot].1) {
            self.last_update_requires_replay |= simplified;
            return Ok(0);
        }
        if let PathDef::On { path } = d {
            self.remember_path_animation_value(id, path, &new);
        }
        self.cell_inputs.remove(&id);
        self.paths[slot].1 = new;
        self.values[id.0] = self.store_point_coordinates(id.0, PathDef::value(&new));
        let updates = self.propagate(id);
        self.last_update_requires_replay |= simplified;
        Ok(updates)
    }

    /// Restores the coordinates saved for a generated regular-polygon vertex.
    /// AlgoPolygonRegularND.java leaves the saved point alone if an endpoint
    /// is undefined, and replaces its coordinates when both are defined.
    pub(crate) fn restore_regular_vertex(&mut self, id: Id, x: f64, y: f64) -> Result<(), Error> {
        let saved = if x.is_nan() && y.is_nan() {
            Value::Undefined
        } else if x.is_finite() && y.is_finite() {
            Value::Point { x, y }
        } else {
            return Err(Error::NotFinite);
        };
        let Def::Polygon(PolygonDef::RegularVertex { a, b, n, k }) = self.def(id) else {
            return Err(Error::NotFree(self.label(id).into()));
        };
        if let Some(value) = algo::polygon::regular_vertex(self, a, b, n, k, Some(saved)) {
            if !value.identical(&self.values[id.0]) {
                self.values[id.0] = value;
                self.propagate(id);
            }
        }
        Ok(())
    }

    /// `GeoElement.setUndefined` by a script: the object is undefined until
    /// it is computed again (a free one until it is defined again), and what
    /// depends on it is recomputed. `None` for an unknown id.
    pub fn set_undefined_until_computed(&mut self, id: Id) -> Option<usize> {
        *self.values.get_mut(id.0)? = Value::Undefined;
        // what reads the fields of the conic finds no type either
        if let Some(slot) = self.conic_slot(id.0) {
            self.conics[slot].1.set_undefined();
        }
        self.forget_circle_record(id.0);
        // Another expression reads the number from the entry of its formula.
        if let (Def::Expr(d), Kind::Number | Kind::Angle) = (self.def(id), self.kind(id)) {
            expr::set_slider_result(self, d, Value::Undefined, false);
        }
        Some(self.propagate(id))
    }

    pub(crate) fn assigned_function(&self, id: Id) -> Option<&expr::Entry> {
        self.function_values.get(&id)
    }

    pub(crate) fn has_assigned_functions(&self) -> bool {
        !self.function_values.is_empty()
    }

    /// Assigns the value of a dependent function while retaining its algorithm.
    pub fn assign_function_value(
        &mut self,
        id: Id,
        variable: &str,
        body: &str,
    ) -> Result<usize, String> {
        if !self.exists(id)
            || self.kind(id) != Kind::Function
            || body.len() > 4096
            || variable.len() > 4096
        {
            return Err("invalid function value".into());
        }
        let function = expr::parse_function_value(self, body, variable);
        if let Some(function) = &function {
            // The assignment does not register new algorithm inputs. Guard
            // against cycles through either definitions or assigned values.
            let mut pending = expr::entry_parents(function).to_vec();
            let mut seen = BTreeSet::new();
            let mut remaining = 20_000usize;
            while let Some(input) = pending.pop() {
                remaining = remaining
                    .checked_sub(1)
                    .ok_or("function value is too complex")?;
                if input == id {
                    return Err("circular function value".into());
                }
                if seen.insert(input) {
                    pending.extend(self.reads(input));
                    if let Some(value) = self.function_values.get(&input) {
                        pending.extend(expr::entry_parents(value).iter().copied());
                    }
                }
            }
        }
        self.reset_replay_flags();
        if let Some(function) = function {
            self.function_values.insert(id, function);
            self.values[id.0] = Value::Function;
        } else {
            self.values[id.0] = Value::Undefined;
        }
        Ok(self.propagate(id))
    }

    /// Overrides the displayed value of an existing text until its defining
    /// expression runs again.
    pub fn set_text_until_computed(&mut self, id: Id, text: String, latex: bool) -> Option<usize> {
        let Def::Expr(def) = self.def(id) else {
            return None;
        };
        if !expr::replace_text_value(self, def, text, latex) {
            return None;
        }
        self.values[id.0] = if self.text_anchor_defined(id) {
            Value::Text
        } else {
            Value::Undefined
        };
        self.place_text(id);
        Some(self.propagate(id))
    }

    /// Changes a free number and recomputes everything that depends on it.
    /// Returns how many dependent objects were recomputed.
    pub fn set_number(&mut self, id: Id, v: f64) -> Result<usize, Error> {
        Ok(self.set_number_if_changed(id, v)?.unwrap_or(0))
    }

    /// Updates the frozen outline of a pen stroke without replacing its object.
    pub fn set_pen_stroke(&mut self, id: Id, data: algo::stroke::StrokeData) -> bool {
        if !matches!(self.defs.get(id.0), Some(Def::PenStroke)) {
            return false;
        }
        self.strokes.insert(id, data);
        self.publish_stroke(id);
        true
    }

    /// Takes the stored points of the stroke `id` as its value, for the
    /// objects that read it.
    pub(crate) fn publish_stroke(&mut self, id: Id) {
        self.values[id.0] = self
            .strokes
            .get(&id)
            .map_or(Value::Undefined, algo::stroke::StrokeData::value);
        self.propagate(id);
    }

    /// Sets the number, returning the number of recomputed objects when the
    /// value or its definition changed.
    pub fn set_number_if_changed(&mut self, id: Id, v: f64) -> Result<Option<usize>, Error> {
        self.update_number(id, v, true)
    }

    /// Sets the root value so its update event can run before the cascade.
    /// The caller must follow this with `finish_number_update`.
    pub fn begin_number_update(&mut self, id: Id, value: f64) -> Result<bool, Error> {
        self.reset_replay_flags();
        self.update_number_value(id, value, true)
    }

    /// Recomputes the dependents after the number's update event.
    pub fn finish_number_update(&mut self, id: Id) -> usize {
        self.propagate(id)
    }

    /// A numeric assignment to a slider widens a literal interval that does
    /// not contain the value; an endpoint that is an expression clamps it.
    pub(crate) fn assign_slider_number(&mut self, id: Id, v: f64) -> Result<usize, Error> {
        Ok(self.update_number(id, v, false)?.unwrap_or(0))
    }

    /// processReplace copies the exact decimal of the input after
    /// GeoNumeric.setValue has limited the displayed double. Expressions
    /// may therefore read a different decimal until the next movement.
    pub(crate) fn type_slider_number(
        &mut self,
        id: Id,
        value: f64,
        rhs: &str,
        saved: bool,
    ) -> Result<(), Error> {
        self.reset_replay_flags();
        self.update_number_value(id, value, false)?;
        if self.kind(id) == Kind::Number {
            expr::record_slider_literal(self, id, rhs);
        }
        if saved {
            expr::record_saved_definition(self, id, rhs);
        }
        let source = match rhs {
            "?" => "NaN",
            "infinity" | "∞" => "Infinity",
            "-infinity" | "-∞" => "-Infinity",
            _ => rhs,
        };
        self.remember_construction_source(id, source);
        let options = self.slider_animation_options.entry(id).or_default();
        options.typed = true;
        options.copied = true;
        self.propagate(id);
        Ok(())
    }

    /// Sets the value, returning the number of recomputed objects when the
    /// value or its definition changed. A drag (`clamp_slider`) stays in the
    /// slider's interval and needs a finite value; an assignment may leave
    /// the slider undefined, as `a = ?` does.
    fn update_number(
        &mut self,
        id: Id,
        v: f64,
        clamp_slider: bool,
    ) -> Result<Option<usize>, Error> {
        self.reset_replay_flags();
        if self.update_number_value(id, v, clamp_slider)? {
            Ok(Some(self.propagate(id)))
        } else {
            // The reference updates the cascade of the number anyway.
            Ok(self.recompute_armed(std::slice::from_ref(&id)))
        }
    }

    fn update_number_value(&mut self, id: Id, v: f64, clamp_slider: bool) -> Result<bool, Error> {
        if let Some(axis) = axis::get(id) {
            return Err(Error::NotFree(axis.label.to_string()));
        }
        let def = *self.defs.get(id.0).ok_or(Error::UnknownObject)?;
        let new_def = match def {
            Def::Number(_) => Def::Number(v),
            Def::Angle(_) => Def::Angle(v),
            Def::AngleObject(d) if d.is_free() => Def::AngleObject(AngleDef {
                source: AngleSource::Free(v),
                ..d
            }),
            _ => return Err(Error::NotFree(self.labels[id.0].clone())),
        };
        if v.is_nan() && clamp_slider || v.is_infinite() && !matches!(new_def, Def::Number(_)) {
            return Err(Error::NotFinite);
        }
        if !clamp_slider {
            self.extend_slider_bounds(id, v);
        }
        // A slider keeps its value in its active interval.
        let (new_def, v) = if matches!(new_def, Def::Number(_)) {
            let v = self.clamp_slider(id, v);
            (Def::Number(v), v)
        } else if let Def::Angle(_) = new_def {
            // `GeoAngle.setValue` ends in `GeoNumeric.setValue`: an angle
            // with an interval stays in it
            let v = self.clamp_slider(id, v);
            (Def::Angle(v), v)
        } else if let Def::AngleObject(d) = new_def {
            // GeoAngle keeps its normalized raw sweep. GeoNumeric
            // limits the reflected value, not that sweep.
            let v = if d.style == AngleStyle::Unbounded {
                self.clamp_slider(id, v)
            } else {
                AngleStyle::Anticlockwise.value(v)
            };
            (
                Def::AngleObject(AngleDef {
                    source: AngleSource::Free(v),
                    ..d
                }),
                v,
            )
        } else {
            (new_def, v)
        };
        // A changed number loses its exact decimal (`GeoNumeric.setValue`),
        // which changes what reads it even when the value stays.
        let had_decimal = expr::forget_decimal(self, id);
        let had_source = self.remove_construction_source(id).is_some();
        self.cell_inputs.remove(&id);
        // Bit equality: `0` to `-0` is a change (`1/a` flips its sign).
        let old = match def {
            Def::Number(old)
            | Def::Angle(old)
            | Def::AngleObject(AngleDef {
                source: AngleSource::Free(old),
                ..
            }) => old,
            _ => unreachable!("the definition is a free scalar"),
        };
        if !had_decimal
            && !had_source
            && old.to_bits() == v.to_bits()
            && self.values[id.0].is_defined()
            // Restoring an angle's interval can change the number
            // used by dependents while keeping its raw sweep.
            && (!matches!(new_def,Def::AngleObject(_)) || self.values[id.0].identical(&self.compute(new_def,id.0)))
        {
            return Ok(false);
        }
        self.defs[id.0] = new_def;
        self.values[id.0] = self.compute(new_def, id.0);
        // a value set by hand is where an animation goes on from
        self.reset_animation_position(id);
        Ok(true)
    }

    /// True when the last coordinate or value update must replay in order
    /// to preserve retained geometry, hidden intersection starts,
    /// inequality vertex helpers or dependent slider clamps.
    pub fn last_update_requires_replay(&self) -> bool {
        self.last_update_requires_replay || self.changed_closest_angle
    }

    /// Closest-point records assigned by the last update, when it is safe to
    /// replace an earlier edit that assigned the same records.
    pub fn replaced_closest_angles(&self) -> &[Id] {
        if self.last_update_requires_replay || self.used_retained_closest_angle {
            &[]
        } else {
            &self.replaced_closest_angles
        }
    }

    fn reset_replay_flags(&mut self) {
        self.last_update_requires_replay = false;
        self.changed_closest_angle = false;
        self.used_retained_closest_angle = false;
        self.replaced_closest_angles.clear();
    }

    /// Rebuilds inequality-vertex algorithms at the current input values,
    /// as when their definitions are read from a saved construction.
    pub fn reset_inequality_vertex_helpers(&mut self) -> bool {
        let mut unlimited = u64::MAX;
        self.reset_inequality_vertex_helpers_with_budget(&mut unlimited)
            .expect("unlimited helper reset")
    }

    /// Starts fresh only for vertex slots evaluated since the last reset.
    /// A checkpoint can therefore repeat at most the slot work its edits
    /// scheduled. Descendants update as usual when a vertex changes.
    pub fn refresh_inequality_vertex_helpers(&mut self) -> bool {
        if self.inequality_helpers.pending.is_empty() {
            return false;
        }
        let pending = std::mem::take(&mut self.inequality_helpers.pending);
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        expr::charge(pending.len() as u64);
        for id in pending {
            dirty.insert(self.evaluation_rank(id));
        }
        self.inequality_helpers.refreshing = true;
        self.propagate_dirty(dirty, 0);
        self.inequality_helpers.refreshing = false;
        true
    }

    /// Rebuilds the helpers in a scratch construction during replay. Charges
    /// the slots before scheduling them and checks the solver work between
    /// recomputations. If the budget runs out, the caller must discard the
    /// partially replayed construction.
    pub fn reset_inequality_vertex_helpers_with_budget(
        &mut self,
        remaining: &mut u64,
    ) -> Option<bool> {
        let slots = self.inequality_helpers.outputs().len() as u64;
        if slots == 0 {
            return Some(false);
        }
        if slots > *remaining {
            return None;
        }
        let start = expr::work_done();
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        self.restart_inequality_vertices(&mut dirty);
        self.propagate_dirty_while(dirty, 0, Propagation::Live, &mut || {
            expr::work_done().wrapping_sub(start) <= *remaining
        })?;
        self.inequality_helpers.pending.clear();
        *remaining = remaining.checked_sub(expr::work_done().wrapping_sub(start))?;
        Some(true)
    }

    fn restart_inequality_vertices(&mut self, dirty: &mut DirtySet) {
        let outputs = self.inequality_helpers.outputs();
        expr::charge(outputs.len() as u64);
        for &id in outputs {
            dirty.insert(self.evaluation_rank(id));
        }
        self.inequality_helpers.clear_history();
    }

    /// Recomputes the descendants of `start` in dependency order.
    ///
    /// A set of dirty indices ([`DirtySet`]) gives the order: the smallest
    /// is taken next. Because children always have larger ranks than their
    /// parents, by the time an object is reached every parent that could
    /// still change has already been handled. Unlike a heap, inserting and
    /// taking cost a few bit operations, which matters when a point has tens
    /// of thousands of children.
    pub(crate) fn propagate(&mut self, start: Id) -> usize {
        self.propagate_outputs(&[start])
    }

    /// The outputs of one algorithm become visible together. A reader
    /// that uses several of them must still run just once.
    ///
    /// The reference computes every algorithm below the changed objects
    /// (`GeoElement.updateCascade`). The kernel follows the values that
    /// changed, so the objects that need more than that are added here (see
    /// [`Self::enqueue_unsettled`]).
    fn propagate_outputs(&mut self, starts: &[Id]) -> usize {
        if starts.is_empty() {
            return 0;
        }
        // Taken out so that `compute` can borrow `self`. If `compute` panics
        // the set is lost, and `fit` gives a clean one on the next update.
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.defs.len());
        let mut transient = DirtySet::default();
        let mut clamped_slider = false;
        let mut from = self.defs.len();
        for &start in starts {
            clamped_slider |=
                self.enqueue_updated_children(start, &mut dirty, false, Some(&mut transient));
            self.enqueue_below_moved_drivers(start, &mut dirty);
            from = from.min(self.evaluation_rank(start));
        }
        let transient_count = if transient.len != 0 {
            self.propagate_dirty_with(transient, 0, Propagation::SliderTransient)
        } else {
            0
        };
        let cascade = self.enqueue_armed_distributions(starts, None, &mut dirty, &mut from);
        self.enqueue_unsettled(starts, &mut dirty, &mut from);
        self.cascade_of_edit = true;
        let recomputed = self.propagate_dirty(dirty, from);
        if cascade {
            expr::set_distribution_cascade(self, None, None);
        }
        // The sweep starts a fresh replay flag. Keep clamps by the initial
        // endpoint listeners alongside changes made during the sweep.
        let listeners: usize = starts
            .iter()
            .map(|&id| self.notify_formula_sliders(id))
            .sum();
        self.last_update_requires_replay |= clamped_slider;
        recomputed + transient_count + listeners
    }

    /// The objects with an armed distribution command: its last build
    /// failed while an older distribution stayed (see `expr::distributions`).
    /// Only the objects recorded as armed when they last computed are
    /// looked at.
    fn armed_distributions(&mut self) -> Vec<Id> {
        if !expr::may_have_armed_distributions(self) {
            return Vec::new();
        }
        let candidates = expr::take_armed(self);
        let mut live = Vec::with_capacity(candidates.len());
        for index in candidates {
            armed_visit();
            if matches!(self.defs.get(index), Some(Def::Expr(d)) if expr::armed_distribution(self, *d))
            {
                live.push(index);
            }
        }
        let armed = live.iter().copied().map(Id).collect();
        expr::give_armed(self, live);
        armed
    }

    /// The armed objects that the update cascade of `starts` reaches, and
    /// the objects on the ways from `starts` to them, by index and in
    /// order; `None` when there is none.
    fn armed_distribution_cascade(
        &mut self,
        starts: &[Id],
        armed: Vec<Id>,
    ) -> Option<(Vec<usize>, Vec<Id>)> {
        if armed.is_empty() {
            return None;
        }
        self.sweep_marks.fit(self.len());
        self.sweep_seen.fit(self.len());
        let mut reached = Vec::new();
        let mut ways = Vec::new();
        for candidate in armed {
            if let Some(on_the_way) = self.ways_to(starts, candidate) {
                reached.push(candidate);
                ways.extend(on_the_way);
            }
        }
        ways.sort_unstable();
        ways.dedup();
        (!reached.is_empty()).then_some((ways, reached))
    }

    /// The objects on the ways from `starts` to `armed` along the
    /// dependency edges, both ends included; `None` when there is none.
    /// Every object on such a way is one `armed` reads, so only those are
    /// visited, however many objects the construction has besides.
    fn ways_to(&mut self, starts: &[Id], armed: Id) -> Option<Vec<usize>> {
        self.sweep_marks.insert(armed.0);
        let mut reads = vec![armed.0];
        let mut pending = vec![armed];
        while let Some(id) = pending.pop() {
            armed_visit();
            for parent in self.reads(id) {
                if parent.0 < self.len() && !self.sweep_marks.contains(parent.0) {
                    self.sweep_marks.insert(parent.0);
                    reads.push(parent.0);
                    pending.push(parent);
                }
            }
        }
        let mut ways = Vec::new();
        let mut pending = Vec::new();
        for &start in starts {
            if start.0 < self.len()
                && self.sweep_marks.contains(start.0)
                && !self.sweep_seen.contains(start.0)
            {
                self.sweep_seen.insert(start.0);
                ways.push(start.0);
                pending.push(start);
            }
        }
        while let Some(id) = pending.pop() {
            for child in self.children[id.0].iter() {
                armed_visit();
                if self.sweep_marks.contains(child.0) && !self.sweep_seen.contains(child.0) {
                    self.sweep_seen.insert(child.0);
                    ways.push(child.0);
                    pending.push(child);
                }
            }
        }
        for &i in &reads {
            self.sweep_marks.remove(i);
        }
        for &i in &ways {
            self.sweep_seen.remove(i);
        }
        ways.contains(&armed.0).then_some(ways)
    }

    /// `GeoElement.updateCascade` computes every algorithm below `starts`,
    /// even where a value stays the same. That matters to a distribution
    /// command whose last build failed: it shows the distribution it kept.
    /// Adds the reached objects with such a command to `dirty`, lowers
    /// `from` to the first of their ranks and names the reached objects
    /// for the sweep; tells whether it did, so that the caller clears the
    /// names after the sweep. `own` names an object redefined with the
    /// definition it has, whose own algorithm computes again.
    fn enqueue_armed_distributions(
        &mut self,
        starts: &[Id],
        own: Option<ExprDef>,
        dirty: &mut DirtySet,
        from: &mut usize,
    ) -> bool {
        let armed = self.armed_distributions();
        if armed.is_empty() {
            expr::clear_armed_distributions(self);
        }
        let Some((reached, armed)) = self.armed_distribution_cascade(starts, armed) else {
            return false;
        };
        for id in armed {
            let rank = self.evaluation_rank(id);
            dirty.insert(rank);
            *from = (*from).min(rank);
        }
        expr::set_distribution_cascade(self, Some(reached), own);
        true
    }

    /// [`Self::propagate`] for an edit that leaves the values as they are,
    /// such as a point moved to its own coordinates: only the distribution
    /// commands below `starts` whose last build failed and the unsettled
    /// objects compute again, as the reference's `updateCascade` does.
    /// `None` when there was none.
    pub(crate) fn recompute_armed(&mut self, starts: &[Id]) -> Option<usize> {
        self.update_again(starts);
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        let mut from = starts
            .iter()
            .map(|&id| self.evaluation_rank(id))
            .min()
            .unwrap_or(0);
        let armed = self.enqueue_armed_distributions(starts, None, &mut dirty, &mut from);
        let unsettled = self.enqueue_unsettled(starts, &mut dirty, &mut from);
        if !armed && !unsettled {
            self.dirty = dirty;
            return None;
        }
        self.cascade_of_edit = true;
        let recomputed = self.propagate_dirty(dirty, from);
        if armed {
            expr::set_distribution_cascade(self, None, None);
        }
        Some(recomputed)
    }

    /// The objects that an update which reaches them changes although the
    /// values they read stay the same, by index:
    ///
    /// - those an exception of a spline kept from their update, and the
    ///   spline itself: its array was resized before the throw, so its next
    ///   `compute` refuses the degree and leaves it undefined;
    /// - a defined spline whose degree is above the point count it
    ///   remembers: the solve was admitted by the count before, the next
    ///   `compute` refuses it.
    ///
    /// Empty without following a dependency in a construction without splines.
    fn unsettled_objects(&self) -> Vec<usize> {
        let mut unsettled = self.analysis.unsettled_splines(self);
        unsettled.extend(self.interrupted.keys().copied());
        unsettled
    }

    /// The unsettled objects below `starts`.
    pub(crate) fn unsettled_below(&self, starts: &[Id]) -> Vec<Id> {
        let unsettled = self.unsettled_objects();
        if unsettled.is_empty() {
            return Vec::new();
        }
        let mut below = vec![false; self.len()];
        let mut pending: Vec<Id> = starts
            .iter()
            .copied()
            .filter(|start| start.0 < below.len())
            .collect();
        while let Some(id) = pending.pop() {
            for child in self.children[id.0].iter() {
                if !std::mem::replace(&mut below[child.0], true) {
                    pending.push(child);
                }
            }
        }
        unsettled
            .into_iter()
            .filter(|&index| below.get(index) == Some(&true))
            .map(Id)
            .collect()
    }

    /// Adds the unsettled objects below `starts` to `dirty`, lowers `from`
    /// to the first of their ranks and tells whether there was one.
    fn enqueue_unsettled(&self, starts: &[Id], dirty: &mut DirtySet, from: &mut usize) -> bool {
        let unsettled = self.unsettled_below(starts);
        for &id in &unsettled {
            let rank = self.evaluation_rank(id);
            dirty.insert(rank);
            *from = (*from).min(rank);
        }
        !unsettled.is_empty()
    }

    /// Whether the update cascade of `id` changes something although `id`
    /// keeps its value (see `unsettled_objects`).
    pub fn update_settles(&self, id: Id) -> bool {
        !self.unsettled_below(std::slice::from_ref(&id)).is_empty()
    }

    /// Whether there is an object that its next update changes although what
    /// it reads stays the same (see `unsettled_objects`).
    pub fn is_unsettled(&self) -> bool {
        !self.unsettled_objects().is_empty()
    }

    /// The object whose exception ended the last update that met one, with
    /// what was not updated then waiting.
    pub fn throwing_object(&self) -> Option<Id> {
        self.interrupted
            .iter()
            .find_map(|(&index, exception)| exception.map(|_| Id(index)))
    }

    /// `Construction.updateConstruction` for the objects it changes: the free
    /// numbers take the values `numbers`, and what reads them, the objects
    /// `random` and the unsettled ones compute once, in construction order.
    /// An exception ends that: the object that threw is returned.
    pub(crate) fn update_construction_with(
        &mut self,
        numbers: &[(Id, f64)],
        random: &[Id],
    ) -> Option<Id> {
        self.reset_replay_flags();
        let mut changed = Vec::new();
        for &(id, value) in numbers {
            if self
                .update_number_value(id, value, true)
                .is_ok_and(|set| set)
            {
                changed.push(id);
            }
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for &id in &changed {
            self.enqueue_updated_children(id, &mut dirty, false, None);
        }
        let unsettled = self.unsettled_objects();
        for index in random.iter().map(|id| id.0).chain(unsettled) {
            dirty.insert(self.evaluation_rank(Id(index)));
        }
        let earlier = self.update_exception.take();
        self.cascade_of_edit = true;
        self.propagate_dirty(dirty, 0);
        let ended = self.update_exception.and(self.throwing_object());
        self.update_exception = self.update_exception.or(earlier);
        ended
    }

    /// `exception` leaves `updateCascade` at the object `id`, which stays as
    /// it was before: what is left in `dirty`, none below the rank `from`,
    /// waits for the next update. A list shows the new values of the objects
    /// in it all the same.
    fn interrupt_update(
        &mut self,
        id: Id,
        exception: algo::analysis::SplineFault,
        dirty: &mut DirtySet,
        mut from: usize,
    ) {
        while let Some(rank) = dirty.pop_first(from) {
            from = rank + 1;
            let waiting = self.evaluation_id(rank);
            self.interrupted.insert(waiting, None);
            if let Def::Expr(d) = self.defs[waiting] {
                if expr::lists_objects(self, d) {
                    expr::set_waiting_list(self, Some(d));
                    self.update_expr(waiting, d);
                    expr::set_waiting_list(self, None);
                    for child in self.children[waiting].iter() {
                        dirty.insert(self.evaluation_rank(child));
                    }
                }
            }
        }
        self.interrupted.insert(id.0, Some(exception));
        self.update_exception = Some(exception);
    }

    /// Whether setting the free number `id` to the value it has computes
    /// something again: a distribution command below it whose last build
    /// failed shows the distribution it kept, and an unsettled object is
    /// updated (see `unsettled_objects`).
    pub fn same_value_update_recomputes(&mut self, id: Id) -> bool {
        if id.0 >= self.len() {
            return false;
        }
        if !self.unsettled_below(std::slice::from_ref(&id)).is_empty() {
            return true;
        }
        let armed = self.armed_distributions();
        self.armed_distribution_cascade(std::slice::from_ref(&id), armed)
            .is_some()
    }

    /// Whether `id` or an object it reads has a distribution command that
    /// built no distribution. A saved file can hold a value that such a
    /// command showed from the distribution it kept before an invalid edit;
    /// the reference computes it again as undefined when it loads the file.
    pub fn reads_failed_distribution(&self, id: Id) -> bool {
        if id.0 >= self.len() {
            return false;
        }
        let mut seen = vec![false; self.len()];
        seen[id.0] = true;
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if matches!(self.defs[id.0], Def::Expr(d) if expr::failed_distribution(self, d)) {
                return true;
            }
            for parent in self.reads(id) {
                if parent.0 < seen.len() && !seen[parent.0] {
                    seen[parent.0] = true;
                    pending.push(parent);
                }
            }
        }
        false
    }

    /// Gives every distribution command the state of a new algorithm, as
    /// the reference has after it rebuilt the construction from its XML (an
    /// undo, a redo or a reload), and every spline (see
    /// [`Self::reset_splines`]), and recomputes what changed. Returns
    /// whether there was something to reset.
    pub fn reset_distribution_caches(&mut self) -> bool {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        let mut changed = false;
        for i in 0..self.len() {
            if matches!(self.defs[i], Def::Expr(d) if expr::reset_distributions(self, d)) {
                dirty.insert(self.evaluation_rank(Id(i)));
                changed = true;
            }
        }
        if changed {
            self.propagate_dirty(dirty, 0);
        } else {
            self.dirty = dirty;
        }
        self.reset_splines() || changed
    }

    /// Makes the splines anew, as the reference does when it rebuilds the
    /// construction, and recomputes what changed. Returns whether one had
    /// another state than a new one.
    pub fn reset_splines(&mut self) -> bool {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        let changed = self.renew_splines(&mut dirty);
        if changed {
            self.propagate_dirty(dirty, 0);
        } else {
            self.dirty = dirty;
        }
        changed
    }

    /// Gives every spline the point count of its list and adds those that
    /// had another state to `dirty`, with what an exception kept from its
    /// update. Returns whether there was something to add.
    fn renew_splines(&mut self, dirty: &mut DirtySet) -> bool {
        let renewed = self.analysis.reset_splines(self);
        let interrupted = std::mem::take(&mut self.interrupted);
        for &index in renewed.iter().chain(interrupted.keys()) {
            dirty.insert(self.evaluation_rank(Id(index)));
        }
        // A reader can hold a value of the functions the spline kept.
        for &index in &renewed {
            for child in self.children[index].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        !renewed.is_empty() || !interrupted.is_empty()
    }

    fn enqueue_updated_children(
        &mut self,
        parent: Id,
        dirty: &mut DirtySet,
        refresh_definitions: bool,
        mut transient: Option<&mut DirtySet>,
    ) -> bool {
        self.anchor_paths.changed(parent);
        if self.saved_slider_bounds.is_empty() && self.inactive_speed_inputs.is_empty() {
            for child in self.children[parent.0].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
            return false;
        }
        // Endpoint listeners resolve the interval while the other bounds
        // still have their current values. Their downstream objects retain
        // the normal dependency order.
        let mut sliders = std::mem::take(&mut self.slider_updates);
        for child in self.children[parent.0].iter() {
            if !self.inactive_speed_inputs.is_empty()
                && self.inactive_speed_inputs.contains(&(parent, child))
            {
                continue;
            }
            if self.is_slider_listener(parent, child) {
                sliders.push(child);
            } else {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        let mut clamped_slider = false;
        for child in sliders.drain(..) {
            let changed = self.update_slider_bounds(child);
            if changed {
                clamped_slider = true;
                if self.is_free_scalar(child) && self.values[child.0].is_defined() {
                    self.remove_construction_source(child);
                }
                let notify = !self.values[child.0].is_defined()
                    || !refresh_definitions && self.samples_bounded_slider();
                if let Some(transient) = transient.as_deref_mut().filter(|_| notify) {
                    // Notify readers while the slider is undefined, before
                    // a pending update of its other endpoint can recover it,
                    // and while a locus still samples another slider between
                    // the endpoints it had.
                    for dependent in self.children[child.0].iter() {
                        if transient.len == 0 {
                            transient.fit(self.len());
                        }
                        transient.insert(self.evaluation_rank(dependent));
                    }
                    if !refresh_definitions {
                        continue;
                    }
                }
            }
            if !self.is_free_scalar(child) {
                // A new endpoint limits the current value without
                // rerunning this number's parent algorithm. Only its
                // readers see the new value.
                if changed {
                    for reader in self.children[child.0].iter() {
                        dirty.insert(self.evaluation_rank(reader));
                    }
                }
            } else if changed || refresh_definitions {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        self.slider_updates = sliders;
        clamped_slider
    }

    /// Whether a locus samples a slider whose endpoints are numbers of the
    /// construction.
    fn samples_bounded_slider(&self) -> bool {
        self.loci.iter().any(|&(i, _)| {
            matches!(self.defs[i], Def::Locus(LocusDef::Slider { slider, .. })
                if self.saved_slider_bounds.contains_key(&slider))
        })
    }

    /// After restoring its mover, AlgoOptimize updates the construction
    /// while its own recursion guard is set. The local search already
    /// handles peers on this mover. Refresh the optimizers on other movers
    /// and propagate changes through their ordinary children.
    fn record_optimizer(
        &mut self,
        owner: Id,
        d: OptimizeDef,
        mode: &mut Propagation<'_>,
        within_budget: &mut dyn FnMut() -> bool,
    ) -> Value {
        if self.optimizer_final_update.is_some() || !d.updates_construction(self) {
            return algo::optimize::record(self, owner, d);
        }
        // The first trial runs the optimizers of the objective, whose own
        // final updates reach the optimizers on other movers.
        if self.optimizers.len() >= 2 {
            let nested = locus::chain(self, d.dependent, d.independent)
                .into_iter()
                .find_map(|i| match self.defs[i] {
                    Def::Optimize(inner) if inner.updates_construction(self) => Some(inner),
                    _ => None,
                });
            if let Some(inner) = nested {
                let movers = [inner.independent, d.independent];
                self.refresh_optimizers(owner, &movers, mode, within_budget);
            }
        }
        let value = algo::optimize::record(self, owner, d);
        if let Some(slot) = self.values.get_mut(owner.0) {
            *slot = value;
        }
        self.refresh_optimizers(owner, &[d.independent], mode, within_budget);
        value
    }

    /// Recomputes the optimizers, except `owner` and those on `movers`.
    fn refresh_optimizers(
        &mut self,
        owner: Id,
        movers: &[Id],
        mode: &mut Propagation<'_>,
        within_budget: &mut dyn FnMut() -> bool,
    ) {
        const MAX_OPTIMIZERS: usize = 256;
        let mut dirty = DirtySet::default();
        for &id in self.optimizers.iter().take(MAX_OPTIMIZERS) {
            if id != owner
                && matches!(self.def(id), Def::Optimize(other) if !movers.contains(&other.independent))
            {
                if dirty.len == 0 {
                    dirty.fit(self.len());
                }
                dirty.insert(self.evaluation_rank(id));
            }
        }
        if dirty.len == 0 {
            return;
        }
        let end = expr::work_done().saturating_add(expr::MAX_EVALUATION_WORK);
        self.optimizer_final_update = Some((owner, end));
        let requires_replay =
            self.last_update_requires_replay() || self.inequality_helpers.changed();
        // The secondary sweep can reach retained geometry and inequality
        // helpers outside the original dependency chain.
        let mode = match mode {
            Propagation::RecordProtocol(before) => Propagation::RecordProtocol(before),
            Propagation::RestoreProtocol(restored) => Propagation::RestoreProtocol(restored),
            Propagation::SliderTransient => Propagation::SliderTransient,
            _ => Propagation::Live,
        };
        expr::with_work_deadline(end, || {
            self.propagate_dirty_while(dirty, 0, mode, within_budget)
        });
        self.last_update_requires_replay |= requires_replay;
        self.optimizer_final_update = None;
    }

    fn propagate_dirty(&mut self, dirty: DirtySet, from: usize) -> usize {
        self.propagate_dirty_with(dirty, from, Propagation::Live)
    }

    fn propagate_dirty_with(
        &mut self,
        dirty: DirtySet,
        from: usize,
        mode: Propagation<'_>,
    ) -> usize {
        let follows = matches!(
            mode,
            Propagation::Live
                | Propagation::Redefinition { .. }
                | Propagation::Reload
                | Propagation::Prepared(_)
        );
        let recomputed = self
            .propagate_dirty_while(dirty, from, mode, &mut || true)
            .expect("unlimited propagation");
        let recomputed = recomputed + self.refresh_parsed_inputs();
        if follows {
            recomputed + self.follow_start_points()
        } else {
            recomputed
        }
    }

    fn propagate_dirty_while(
        &mut self,
        mut dirty: DirtySet,
        mut from: usize,
        mut mode: Propagation<'_>,
        within_budget: &mut dyn FnMut() -> bool,
    ) -> Option<usize> {
        let mut prepare = None;
        if let Propagation::Prepared(call) = mode {
            prepare = Some(call);
            mode = Propagation::Live;
        }
        let rebuild_records = matches!(
            mode,
            Propagation::Redefinition {
                rebuild_records: true,
                ..
            } | Propagation::Reload
        );
        let redefining = matches!(mode, Propagation::Redefinition { .. });
        // The nested pass completes its own dirty set in dependency order.
        // It cannot recursively start another endpoint pass.
        let observe_transient =
            matches!(mode, Propagation::Live | Propagation::Redefinition { .. });
        let refresh_proofs = matches!(
            mode,
            Propagation::Redefinition {
                refresh_proofs: true,
                ..
            }
        );
        self.reset_replay_flags();
        let cascade_of_edit = std::mem::take(&mut self.cascade_of_edit);
        self.inequality_helpers.begin_update();
        self.function_roots.clear();
        self.clips.clear();
        self.analysis.clear();
        self.images.clear_frames();
        let mut recomputed = 0;
        let mut transient = DirtySet::default();
        let mut restored_pairs = BTreeSet::new();
        let mut density_plots = Vec::new();
        let final_update_end = self.optimizer_final_update.map(|(_, end)| end);
        let tool_epoch = self.begin_tool_update();
        while let Some(rank) = dirty.pop_first(from) {
            if !within_budget() {
                return None;
            }
            if let Some(end) = final_update_end {
                if expr::work_done() >= end {
                    // The pending bits belong only to this sweep. Dropping
                    // them keeps the reusable dirty set empty between edits.
                    self.last_update_requires_replay |= self.inequality_helpers.changed();
                    return Some(recomputed);
                }
                expr::charge(1);
            }
            from = rank + 1;
            let i = self.evaluation_id(rank);
            if cascade_of_edit && !self.interrupted.is_empty() {
                self.interrupted.remove(&i);
            }
            if !self.rigid_removals.is_empty() && rigid::removed_label(&self.labels[i]) {
                continue;
            }
            if matches!(mode, Propagation::RestoreProtocol(restored) if restored.binary_search(&i).is_ok())
            {
                continue;
            }
            if prepare
                .as_mut()
                .is_some_and(|prepare| prepare(self, i, &mut dirty))
            {
                continue;
            }
            let mut def = self.defs[i];
            if self.function_values.contains_key(&Id(i)) && expr::replaces_function_value(self, def)
            {
                self.function_values.remove(&Id(i));
            }
            let saved = match &mut mode {
                Propagation::RecordProtocol(before) => {
                    if let Def::Point(PointDef::InequalityVertex { owner, .. }) = def {
                        // An output can choose a shared helper even when its
                        // coordinates stay the same.
                        for index in [owner.0, i] {
                            before.entry(index).or_insert_with(|| {
                                self.protocol_record(index)
                                    .expect("inequality vertex record")
                            });
                        }
                        None
                    } else if !before.contains_key(&i) {
                        self.protocol_record(i)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let refresh_definitions = match &mode {
                Propagation::Redefinition { refresh, .. } => match refresh {
                    DefinitionRefresh::All => true,
                    DefinitionRefresh::Selected(definitions) => definitions.contains(rank),
                },
                _ => false,
            };
            recomputed += 1;
            self.list_paths.mark_seen(i);
            self.forget_symbolic_resolution(Id(i));
            if let Some(children) = self.self_circle_updates.get(&Id(i)) {
                for &child in children {
                    dirty.insert(self.evaluation_rank(child));
                }
            }
            // The readers of a data function do not follow its lists before
            // the construction is made anew.
            let unread = !rebuild_records && matches!(def, Def::Calculus(CalculusDef::Data { .. }));
            if refresh_definitions && !unread {
                // A rule can use the structure of an ancestor even when
                // intermediate objects have exactly the same value.
                for child in self.children[i].iter() {
                    let rank = self.evaluation_rank(child);
                    dirty.insert(rank);
                    if let Propagation::Redefinition {
                        refresh: DefinitionRefresh::Selected(definitions),
                        ..
                    } = &mut mode
                    {
                        definitions.insert(rank);
                    }
                }
                def = self.refresh_intersection_definition(i, def, &mut restored_pairs);
            }
            match def {
                Def::ToolOutput {
                    invocation, output, ..
                } => {
                    self.update_tool_output(Id(i), invocation, output, tool_epoch);
                }
                Def::Lines(LineDef::TangentPoint { .. } | LineDef::TangentLine { .. })
                | Def::ConicPart(
                    ConicPartDef::TangentPoint { .. } | ConicPartDef::TangentLine { .. },
                ) => {
                    if !self.update_tangent(i, TangentDef::of(def).expect("tangent definition")) {
                        continue;
                    }
                }
                Def::Measure(MeasureDef::Attach(d)) if d.keep_value(self, self.values[i]) => {
                    continue;
                }
                Def::Expr(d) => {
                    if !self.update_expr(i, d) {
                        continue;
                    }
                }
                Def::GeneralConic(d) => {
                    if !self.update_conic(i, d, rebuild_records) {
                        continue;
                    }
                }
                Def::IntersectCircles {
                    c1,
                    c2,
                    which,
                    special: Some(false),
                } if self.continuous() && c1 != c2 => {
                    let value = self.indexed_circle_value(i, c1, c2, which);
                    if value.identical(&self.values[i]) {
                        continue;
                    }
                    self.values[i] = value;
                }
                Def::IntersectConics(d) => {
                    if !self.update_conic_intersection(i, d, refresh_definitions) {
                        continue;
                    }
                }
                Def::IntersectLineConic(d) => {
                    if !self.update_line_conic(i, d, refresh_definitions) {
                        continue;
                    }
                }
                Def::IntersectLineCircle { .. }
                | Def::ConicPart(ConicPartDef::IntersectLine { .. }) => {
                    let d = LineConicDef::from_indexed(def).expect("indexed line/conic output");
                    if !self.update_line_conic(i, d, refresh_definitions) {
                        continue;
                    }
                }
                Def::Path(d) if d.has_state() => {
                    let driver_moved = self.list_paths.take_driver_update(Id(i));
                    if !self.update_path(i, d) && !driver_moved {
                        continue;
                    }
                }
                Def::Arc(ArcDef::Frozen { .. }) | Def::Locus(LocusDef::Frozen) => continue,
                Def::Arc(d) if d.has_record() => {
                    if !self.update_arc(i, d, rebuild_records) {
                        continue;
                    }
                }
                Def::Lines(LineDef::CommonTangent(d)) => {
                    if !self.update_common_tangent(i, d) {
                        continue;
                    }
                }
                Def::ImplicitCurve(index) => {
                    // A change of class replaces the displayed equation. Two
                    // consecutive slider values can restore the old degree
                    // while leaving the new display form in place.
                    let previous_kind = self.kind(Id(i));
                    self.values[i] = expr::equation::implicit::update(self, index);
                    self.last_update_requires_replay |= self.kind(Id(i)) != previous_kind;
                }
                Def::Equation(d) => {
                    if !self.update_equation(i, d) {
                        continue;
                    }
                }
                Def::Conditional {
                    args,
                    kind: Kind::Segment,
                } => {
                    let id = Id(i);
                    let previous = (self.values[i], self.segment_carriers.get(&id).copied());
                    let (value, carrier) = self.conditional_segment(args, previous);
                    if value.identical(&previous.0) && carrier == previous.1 {
                        continue;
                    }
                    self.values[i] = value;
                    self.set_segment_carrier(id, carrier);
                }
                // AlgoAreCongruent computes the comparison before writing
                // its Boolean, so a failed conic comparison keeps the value.
                Def::Predicate(PredicateDef::Congruent(a, b))
                    if algo::predicate::invalid_conic_congruence(self, a, b) =>
                {
                    continue;
                }
                // A redefinition can change the structure the proof reads
                // (a free point put on a path): the reference rebuilds it.
                Def::Prove(d) if refresh_definitions && refresh_proofs => {
                    self.proof_intersections.replay_rank = Some(self.proof_rank(Id(i)));
                    // A redefined statement is rewritten again, and the
                    // reference's rebuild then reads the rewritten Boolean.
                    if self.rewrite_proof_statement(d.statement) {
                        if let Def::Expr(e) = self.defs[d.statement.0] {
                            self.update_expr(d.statement.0, e);
                        }
                    }
                    self.values[i] = self.record_proof(Id(i), d);
                    self.proof_intersections.replay_rank = None;
                }
                // The result does not depend on positions.
                Def::Prove(_) => continue,
                Def::Chart(d) => {
                    let id = Id(i);
                    let views = self.chart(id).and_then(|chart| chart.dot_views);
                    let changed = if let Some(shown) = views {
                        let data = d.compute_unpositioned(self, Some(id));
                        if shown != [false; 2] && data.dot_stack.is_some() {
                            density_plots.push((id, shown[1]));
                        }
                        self.set_chart_data(id, data)
                    } else {
                        self.update_chart(id, d)
                    };
                    if !changed {
                        continue;
                    }
                }
                Def::Walk(d) => {
                    if !self.update_walk(Id(i), d) {
                        continue;
                    }
                }
                Def::Locus(d) => {
                    if cascade_of_edit {
                        self.analysis.take_copy_exception();
                    }
                    let data = locus::record(self, d, Id(i));
                    if cascade_of_edit {
                        if let Some(exception) = self.analysis.take_copy_exception() {
                            self.interrupt_update(Id(i), exception, &mut dirty, from);
                            break;
                        }
                    }
                    if !self.update_locus(i, |_| data) {
                        continue;
                    }
                }
                Def::Discrete(d) => {
                    if !self.update_locus(i, |c| d.record(c, c.locus(Id(i)))) {
                        continue;
                    }
                }
                Def::Calculus(d) if d.has_record() => {
                    if !self.update_calculus(i, &d) {
                        continue;
                    }
                }
                Def::Vector(VectorDef::ApplyMatrix {
                    matrix,
                    src,
                    kind: Kind::PenStroke,
                }) => {
                    self.values[i] = self.update_attached_stroke(Id(i), src, matrix);
                }
                def if def.free_scalar().is_some()
                    && self.slider_bound_parents(Id(i)).next().is_some() =>
                {
                    if refresh_definitions && !self.update_slider_bounds(Id(i)) {
                        continue;
                    }
                }
                Def::Optimize(d) => {
                    if self
                        .optimizer_final_update
                        .is_some_and(|(owner, _)| owner == Id(i))
                    {
                        continue;
                    }
                    let d = match algo::optimize::disabled(self, d) {
                        Some(disabled) => {
                            self.defs[i] = Def::Optimize(disabled);
                            disabled
                        }
                        None => d,
                    };
                    let old = self.values[i];
                    let new = self.record_optimizer(Id(i), d, &mut mode, within_budget);
                    if new.identical(&old) {
                        continue;
                    }
                    self.values[i] = new;
                }
                _ => {
                    if matches!(def, Def::IntersectBoundary(d) if d.retains_output(self)) {
                        continue;
                    }
                    if matches!(def, Def::Point(PointDef::InequalityVertex { .. }))
                        && !self.inequality_helpers.refreshing
                    {
                        self.inequality_helpers.pending.insert(Id(i));
                    }
                    if matches!(def, Def::Vector(VectorDef::Between(..))) {
                        self.reset_unnamed_start(Id(i));
                    }
                    if redefining && def.kind() == Kind::Image {
                        self.refresh_image_placement(Id(i), def);
                    }
                    let new = match def {
                        Def::Point(PointDef::Closest { path, point }) => {
                            self.closest_point(i, path, point, true)
                        }
                        Def::Lines(
                            LineDef::AngleBisectorPoints { .. }
                            | LineDef::AngleBisectorLines { .. },
                        ) => self.update_bisector(i, def),
                        _ => self.compute(def, i),
                    };
                    if matches!(def, Def::Analysis(_)) {
                        self.last_update_requires_replay |= self.analysis.spline_is_ordered(Id(i));
                    }
                    if let Some(exception) = self.spline_fault(Id(i)).filter(|_| cascade_of_edit) {
                        self.interrupt_update(Id(i), exception, &mut dirty, from);
                        break;
                    }
                    // A parent algorithm sets the result again, subject to
                    // the interval CmdSlider put on the dependent numeric.
                    let new = match new {
                        Value::Number(v)
                            if !def.is_free() && self.saved_slider_bounds.contains_key(&Id(i)) =>
                        {
                            Value::Number(self.clamp_slider(Id(i), v))
                        }
                        _ => new,
                    };
                    // A through-point circle can become undefined during
                    // redefinition and retain the type it had at the start
                    // of that update. An already undefined circle starts the
                    // rebuild without its old type.
                    let reset_circle_record = rebuild_records
                        && !(redefining
                            && matches!(def, Def::CircleThrough { .. })
                            && self.values[i].is_defined());
                    let record_changed = self.keep_circle_record(i, def, new, reset_circle_record);
                    if let Def::IntersectBoundary(intersection) = def {
                        if let Some(saved) = intersection.with_root(new) {
                            self.defs[i] = Def::IntersectBoundary(saved);
                            self.last_update_requires_replay = true;
                        }
                    }
                    let old = if def.kind() == Kind::Point {
                        self.stored_value(Id(i))
                    } else {
                        self.values[i]
                    };
                    if new.identical(&old)
                        && !record_changed
                        // An anonymous vertex can anchor a list whose later
                        // entries changed while its first point stayed put.
                        && !(matches!(def, Def::Point(PointDef::InequalityVertex { .. }))
                            && self.labels[i].starts_with('\0'))
                        && !matches!(
                            def.kind(),
                            Kind::Curve | Kind::Image | Kind::Polygon | Kind::PolyLine | Kind::InputBox
                        )
                        && !matches!(
                            def,
                            Def::Conditional {
                                kind: Kind::Circle
                                    | Kind::Conic
                                    | Kind::Arc
                                    | Kind::Sector
                                    | Kind::Locus,
                                ..
                            }
                        )
                    {
                        // An undefined endpoint leaves this vertex at its
                        // previous coordinates, so replay the edit that set them.
                        if matches!(def, Def::Polygon(PolygonDef::RegularVertex { a, b, .. })
                            if new.is_defined() && (self.point(a).is_none() || self.point(b).is_none()))
                        {
                            self.last_update_requires_replay = true;
                        }
                        // Direct placement can define Point(circle) using
                        // retained geometry. The next path algorithm update
                        // clears it even if the circle's record stayed equal.
                        if def.kind() == Kind::Circle && !new.is_defined() {
                            for child in self.children[i].iter() {
                                if matches!(self.def(child), Def::Path(PathDef::On { path }) if path == Id(i))
                                    && self.value(child).is_defined()
                                {
                                    dirty.insert(self.evaluation_rank(child));
                                }
                            }
                        }
                        continue;
                    }
                    // Shape records can change while their summary values stay equal.
                    self.values[i] = if def.kind() == Kind::Point {
                        self.store_point_coordinates(i, new)
                    } else {
                        new
                    };
                    if !new.is_defined()
                        && (record_changed
                            || matches!(def, Def::Polygon(PolygonDef::RegularVertex { .. })))
                    {
                        self.last_update_requires_replay = true;
                    }
                }
            }
            if let (Propagation::RecordProtocol(before), Some(saved)) = (&mut mode, saved) {
                before.insert(i, saved);
            }
            if matches!(
                mode,
                Propagation::Live | Propagation::Reload | Propagation::Redefinition { .. }
            ) && !self.output_labels.is_empty()
            {
                self.publish_output_label(Id(i));
            }
            if def.kind().is_number()
                && !self.saved_slider_bounds.is_empty()
                && matches!(
                    mode,
                    Propagation::Live | Propagation::Redefinition { .. } | Propagation::Reload
                )
            {
                recomputed += self.resolve_passive_sliders(Id(i), within_budget)?;
            }
            // Structural refresh queues descendants even when the value
            // is unchanged. A changed numeric endpoint must also notify
            // its slider listeners before the next endpoint is evaluated.
            if (!refresh_definitions
                || def.kind() == Kind::Number && !self.saved_slider_bounds.is_empty())
                && !unread
                && self.enqueue_updated_children(
                    Id(i),
                    &mut dirty,
                    false,
                    observe_transient.then_some(&mut transient),
                )
            {
                if transient.len != 0 {
                    recomputed += self.propagate_dirty_while(
                        std::mem::take(&mut transient),
                        0,
                        Propagation::SliderTransient,
                        within_budget,
                    )?;
                    transient = std::mem::take(&mut self.dirty);
                }
                self.last_update_requires_replay = true;
            }
        }

        for (id, second) in density_plots {
            self.position_density_plot(id, second);
        }
        if matches!(mode, Propagation::Live | Propagation::Redefinition { .. }) {
            expr::point_anchor::Placements::refresh(self, within_budget)?;
        }
        self.last_update_requires_replay |= self.inequality_helpers.changed();
        self.dirty = dirty;
        Some(recomputed)
    }

    /// `GeoNumeric.update` of a slider endpoint: every slider listening to
    /// it resolves its interval (`resolveMinMax`), and a slider whose value
    /// this changes runs its own cascade (`updateCascade`), which reaches
    /// the endpoint again. An endpoint that reads its slider has no edge in
    /// the dependency order (`Bound::Passive`), so that cascade is a nested
    /// pass over the slider's dependents.
    // A changed free input or a redefinition is the start of its
    // update, outside the sweep that notifies computed endpoints.
    fn notify_formula_sliders(&mut self, endpoint: Id) -> usize {
        if !self.kind(endpoint).is_number()
            || !self.saved_slider_bounds.iter().any(|(&owner, ends)| {
                !self.is_free_scalar(owner)
                    && ends
                        .iter()
                        .flatten()
                        .any(|b| matches!(*b,slider::Bound::Passive(id) if id==endpoint))
            })
        {
            return 0;
        }
        self.resolve_passive_sliders(endpoint, &mut || true)
            .unwrap_or_default()
    }

    fn resolve_passive_sliders(
        &mut self,
        endpoint: Id,
        within_budget: &mut dyn FnMut() -> bool,
    ) -> Option<usize> {
        const MAX_DEPTH: u8 = 8;
        if self.passive_slider_depth >= MAX_DEPTH {
            return Some(0);
        }
        let mut listeners: Vec<Id> = self
            .saved_slider_bounds
            .iter()
            .filter(|&(&owner, bounds)| {
                owner != endpoint
                    && bounds
                        .iter()
                        .flatten()
                        .any(|b| matches!(*b, slider::Bound::Passive(id) if id == endpoint))
            })
            .map(|(&owner, _)| owner)
            .collect();
        listeners.sort_unstable();
        let mut recomputed = 0;
        for slider in listeners {
            if !self.update_slider_bounds(slider) {
                continue;
            }
            if self.is_free_scalar(slider) && self.values[slider.0].is_defined() {
                self.remove_construction_source(slider);
            }
            self.last_update_requires_replay = true;
            let mut dirty = DirtySet::default();
            dirty.fit(self.len());
            for child in self.children[slider.0].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
            let outer = std::mem::take(&mut self.dirty);
            self.passive_slider_depth += 1;
            let nested = self.propagate_dirty_while(dirty, 0, Propagation::Live, within_budget);
            self.passive_slider_depth -= 1;
            self.dirty = outer;
            recomputed += nested?;
        }
        Some(recomputed)
    }

    fn rebuild_self_circle_updates(&mut self) {
        self.self_circle_updates.clear();
        for index in 0..self.self_circle_outputs.len() {
            let output = self.self_circle_outputs[index];
            if let Def::IntersectCircles { c1, c2, .. } = self.def(output) {
                if c1 == c2 {
                    self.track_self_circle_update(c1, output);
                }
            }
        }
    }

    fn track_self_circle_update(&mut self, circle: Id, output: Id) {
        let mut pending = vec![(circle, output)];
        let mut remaining = MAX_REDEFINITION_EDGES;
        while let Some((input, dependent)) = pending.pop() {
            if !self
                .self_circle_updates
                .entry(input)
                .or_default()
                .insert(dependent)
            {
                continue;
            }
            let reads = self.reads(input);
            let Some(next) = remaining.checked_sub(reads.len()) else {
                break;
            };
            remaining = next;
            pending.extend(reads.into_iter().map(|parent| (parent, input)));
        }
    }

    fn refresh_intersection_definition(
        &mut self,
        i: usize,
        def: Def,
        restored_pairs: &mut BTreeSet<(Id, Id)>,
    ) -> Def {
        use algo::intersect::{circles, circles_special_point};
        let (def, key, swap) = match def {
            Def::IntersectLineCircle { .. } | Def::IntersectLineConic(_) => {
                let (line, circle, which) = match def {
                    Def::IntersectLineCircle {
                        line,
                        circle,
                        which,
                    } => (line, circle, which),
                    Def::IntersectLineConic(d)
                        if self.kind(d.line) == Kind::Line
                            && self.kind(d.conic) == Kind::Circle =>
                    {
                        let which = match d.output {
                            algo::intersect::pair::Output::Index(i)
                            | algo::intersect::pair::Output::Slot(i) => i as u8,
                            _ => 0,
                        };
                        if which >= 2 {
                            return def;
                        }
                        (d.line, d.conic, which)
                    }
                    _ => return def,
                };
                let previous = self.hints[i];
                let hint = algo::intersect::hint(self, &def);
                self.hints[i] = hint;
                let key = (line, circle);
                let swap = (!restored_pairs.contains(&key))
                    .then(|| self.restored_line_circle_swap(i, previous, hint, key, which))
                    .flatten();
                (def, key, swap)
            }
            Def::IntersectCircles { c1, c2, which, .. } => {
                let hint = self.hints[i];
                let shared = circles_special_point(self, c1, c2, hint);
                let special = shared.is_some();
                let key = (c1, c2);
                // A redefinition restores the slot from the current point
                // below, so its old permutation must not also be applied.
                if self
                    .indexed_circles
                    .get(&key)
                    .is_some_and(|(owner, _)| *owner == i)
                {
                    self.indexed_circles.remove(&key);
                }
                let swap = if restored_pairs.contains(&key) {
                    None
                } else if let Some(point) = shared {
                    // The rebuild restores the labelled slot from the file.
                    // A different point in slot one sends the shared point
                    // to slot two even when it is closer to slot one.
                    (which == 0 && c1 != c2).then(|| {
                        self.point(Id(i)).zip(self.point(point)).is_some_and(
                            |((x, y), (px, py))| {
                                (x - px).hypot(y - py) > crate::tol::STANDARD_PRECISION
                            },
                        )
                    })
                } else {
                    self.closest_restored_slot(i, key, |slot| {
                        circles(self, c1, c2, which ^ slot, false, hint)
                    })
                };
                (
                    Def::IntersectCircles {
                        c1,
                        c2,
                        which,
                        special: Some(special),
                    },
                    key,
                    swap,
                )
            }
            _ => return def,
        };
        if let Some(swap) = swap {
            restored_pairs.insert(key);
            if swap {
                self.intersection_swaps.insert(key);
            } else {
                self.intersection_swaps.remove(&key);
            }
        }
        self.defs[i] = def;
        def
    }

    fn restored_line_circle_swap(
        &self,
        i: usize,
        previous: algo::intersect::Hint,
        hint: algo::intersect::Hint,
        key: (Id, Id),
        which: u8,
    ) -> Option<bool> {
        use algo::intersect::{line_circle, Hint};
        let (line, circle) = key;
        if matches!(hint, Hint::Point(_)) && previous.keeps_line_circle_point(self, circle) {
            // Both old and new hints describe points on the circle. Keep
            // the same named intersection if dependency order picks the
            // other point first after the rebuild.
            return Some(self.intersection_swaps.contains(&key) ^ (previous != hint));
        }
        self.closest_restored_slot(i, key, |slot| {
            line_circle(self, line, circle, which ^ slot, hint)
        })
    }

    fn closest_restored_slot(
        &self,
        i: usize,
        key: (Id, Id),
        candidate: impl Fn(u8) -> Option<Value>,
    ) -> Option<bool> {
        let (x, y) = self.point(Id(i))?;
        let distance = |value: Value| {
            let Value::Point { x: px, y: py } = value.cartesian() else {
                return None;
            };
            Some((x - px).hypot(y - py))
        };
        let a = candidate(0).and_then(distance)?;
        let b = candidate(1).and_then(distance)?;
        Some(b < a || a == b && self.intersection_swaps.contains(&key))
    }

    fn has_text_corner(&self, id: Id) -> bool {
        self.children(id).any(|child| {
            matches!(self.def(child), Def::Point(PointDef::DrawableCorner { source, .. }) if source == id)
        })
    }

    /// Recomputes the expression object `i`; tells whether its children
    /// must follow. An expression compares its raw result, infinities kept.
    /// Kept out of line so that the loop of [`Self::propagate`] stays small.
    #[inline(never)]
    fn update_expr(&mut self, i: usize, d: ExprDef) -> bool {
        let revision = expr::list_record_revision(self, d);
        let (mut value, mut changed) = expr::update(self, Id(i), d);
        if d.kind().is_number() && self.saved_slider_bounds.contains_key(&Id(i)) {
            if let Value::Number(v) = value {
                let limited = self.clamp_slider(Id(i), v);
                if limited.to_bits() != v.to_bits() {
                    value = Value::Number(limited);
                    expr::set_slider_result(self, d, value, true);
                    changed |= !self.values[i].identical(&value);
                }
            }
        }
        self.values[i] = if d.kind() == Kind::Text {
            let shown = if self.text_anchor_defined(Id(i)) {
                value
            } else {
                Value::Undefined
            };
            changed |= self.values[i] != shown;
            shown
        } else if d.kind() == Kind::Point {
            self.store_point_coordinates(i, value)
        } else {
            value
        };
        if d.kind() == Kind::List && self.appearances.contains_key(&Id(i)) {
            self.clamp_list_selection(Id(i));
        }
        let has_corner = d.kind() == Kind::Text && self.has_text_corner(Id(i));
        if has_corner {
            self.place_text(Id(i));
        }
        let record_changed = revision.is_some() && revision != expr::list_record_revision(self, d);
        // AlgoIf updates the conic's dependents even when a recomputed
        // condition selects the same branch. The first update on a new path
        // type projects its points, and the next uses the supplied parameter.
        let conic_condition = d.kind() == Kind::Boolean
            && self.children(Id(i)).any(|child| {
                matches!(
                    self.defs[child.0],
                    Def::Conditional {
                        kind: Kind::Conic | Kind::Circle,
                        ..
                    }
                )
            });
        let order_changed = d.kind() == Kind::List && self.refresh_locus_list_path(Id(i));
        self.queue_parsed_inputs(Id(i), Def::Expr(d));
        self.last_update_requires_replay |= record_changed | expr::take_distribution_history(self);
        changed || record_changed || has_corner || conic_condition || order_changed
    }

    /// Recomputes the conic record of object `i` from its previous record;
    /// tells whether its children must follow: whether the record changed,
    /// bit for bit. Out of line like [`Self::update_expr`].
    #[inline(never)]
    fn update_conic(&mut self, i: usize, d: GeneralConicDef, rebuild: bool) -> bool {
        let Some(slot) = self.conic_slot(i) else {
            return false;
        };
        let fresh = ConicData::new();
        let previous = if rebuild {
            &fresh
        } else {
            &self.conics[slot].1
        };
        let new = d.record(self, previous);
        if new.same(&self.conics[slot].1) {
            return false;
        }
        self.conics[slot].1 = new;
        self.values[i] = algo::general_conic::value(d.kind(), &new);
        self.last_update_requires_replay |= !new.defined || self.continuous();
        true
    }

    /// Each output tracks its own direction. Comparing normals gives the
    /// same dot product as comparing the directions (b, -a).
    fn update_bisector(&mut self, i: usize, def: Def) -> Value {
        let next = self.compute(def, i);
        // Even a small turn affects the branch chosen by the next edit.
        self.last_update_requires_replay |=
            self.continuous_conic_intersections && !next.identical(&self.values[i]);
        let Value::Line { a, b, c } = next else {
            if matches!(def, Def::Lines(LineDef::AngleBisectorLines { .. })) {
                if let Value::Line { a, b, .. } = self.values[i] {
                    self.hidden_bisector_normals.insert(i, (a, b));
                }
            }
            return next;
        };
        let previous = match self.values[i] {
            Value::Line { a, b, .. } => Some((a, b)),
            _ => self.hidden_bisector_normals.remove(&i),
        };
        if self.continuous_conic_intersections && previous.is_some_and(|(x, y)| a * x + b * y < 0.)
        {
            return Value::Line {
                a: -a,
                b: -b,
                c: -c,
            };
        }
        next
    }

    pub(crate) fn continuous(&self) -> bool {
        self.continuous_conic_intersections
    }

    /// Track intersections, tangent branches, bisectors and conic axes on edits.
    pub fn set_conic_intersections_continuous(&mut self, continuous: bool) {
        if self.continuous() == continuous {
            return;
        }
        self.continuous_conic_intersections = continuous;
        self.indexed_circles.clear();
        // Seed from the current operands before the first live edit.
        if continuous {
            for i in 0..self.len() {
                if let Def::IntersectCircles {
                    c1,
                    c2,
                    which,
                    special: Some(false),
                } = self.defs[i]
                {
                    if c1 != c2 {
                        self.indexed_circle_value(i, c1, c2, which);
                    }
                }
            }
        }
    }

    #[inline(never)]
    fn indexed_circle_value(&mut self, i: usize, c1: Id, c2: Id, which: u8) -> Value {
        let key = (c1, c2);
        let swap = self.intersection_swaps.contains(&key);
        let d = PairDef::indexed(c1, c2, which ^ u8::from(swap));
        // Take the state out while reading the operands. A second output
        // sees unchanged operands and reads the same pair of slots.
        let (owner, mut state) = self
            .indexed_circles
            .remove(&key)
            .unwrap_or_else(|| (i, Box::new(d.create(self, None, true))));
        state.refresh(d, self, true);
        let value = state.value(d, self).unwrap_or(Value::Undefined);
        self.indexed_circles.insert(key, (owner, state));
        value
    }

    /// With path and region parameters disabled, project the previous
    /// coordinates when the carrier changes.
    pub fn set_use_path_and_region_parameters(&mut self, enabled: bool) {
        self.project_constrained_points = !enabled;
    }

    pub(crate) fn project_constrained_points(&self) -> bool {
        self.project_constrained_points
    }

    fn conic_intersection_slot(&self, i: usize) -> Option<usize> {
        self.conic_intersections
            .binary_search_by_key(&i, |&(owner, _)| owner)
            .ok()
    }

    /// Compact branch assignments of the conic pairs and of the pairs of
    /// tangents in an undo checkpoint.
    pub fn conic_intersection_order(&self) -> Vec<(&str, ConicIntersectionOrder)> {
        let mut pairs = std::collections::BTreeMap::new();
        let conics = self.conic_intersections.iter().take(1024).rev();
        let mut orders: Vec<_> = conics
            .filter_map(|(index, own)| {
                let Def::IntersectConics(def) = self.defs[*index] else {
                    return None;
                };
                let latest = pairs.entry((def.first, def.second)).or_insert(own);
                let order = SavedOrder::Conics(def.with_pair_order(latest, own));
                Some((*index, order))
            })
            .chain(self.tangent_order())
            .chain(
                self.common_tangents
                    .iter()
                    .map(|(i, state)| (*i, SavedOrder::CommonTangent(state.save(self.values[*i])))),
            )
            .collect();
        // Restoring starts at the end, with the objects others depend on.
        orders.sort_by_key(|&(index, _)| std::cmp::Reverse(index));
        orders
            .into_iter()
            .map(|(index, order)| (&*self.labels[index], ConicIntersectionOrder(order)))
            .collect()
    }

    /// Re-solves the restored operands with their saved slot order. With
    /// `read` this is an undo step, which is a file in the reference.
    pub fn restore_conic_intersection_order(
        &mut self,
        saved: &[(String, ConicIntersectionOrder)],
        read: bool,
    ) -> Vec<crate::script::saved::Property> {
        let mut changed_orders = Vec::new();
        let mut common = std::collections::BTreeMap::new();
        for (label, order) in saved {
            if let SavedOrder::CommonTangent(line) = order.0 {
                let Some(id) = self.id(label) else { continue };
                let Def::Lines(LineDef::CommonTangent(d)) = self.def(id) else {
                    continue;
                };
                let owner = self.output_owner(id).unwrap_or(id);
                let lines = common.entry(owner).or_insert([None; 4]);
                if !read || !label.starts_with('\0') {
                    lines[usize::from(d.which)] = Some(line);
                }
            }
        }
        for (label, order) in saved.iter().rev() {
            let Some(id) = self.id(label) else { continue };
            let order = match order.0 {
                SavedOrder::Conics(order) => order,
                SavedOrder::Tangents(line) => {
                    self.put_tangents_on(id, line, read);
                    continue;
                }
                SavedOrder::CommonTangent(_) => {
                    let owner = self.output_owner(id).unwrap_or(id);
                    if let Some(saved) = common.remove(&owner) {
                        if !read {
                            self.rollback_common_tangents(owner, saved);
                            continue;
                        }
                        // Only now are the two conics at their restored places.
                        // A slot omitted from the XML starts on its natural line.
                        let mut lines = [[f64::NAN; 3]; 4];
                        let mut named = None;
                        for output in self.output_slots(owner).unwrap_or_default() {
                            let Def::Lines(LineDef::CommonTangent(d)) = self.def(output) else {
                                continue;
                            };
                            if !self.label(output).starts_with('\0') {
                                named.get_or_insert(output);
                            }
                            let at = usize::from(d.which);
                            let line = saved[at].map(|contact| contact.line).or_else(|| {
                                CommonTangentDef::new(d.first, d.second, d.which).value(self)
                            });
                            if let Some(Value::Line { a, b, c }) = line {
                                lines[at] = [a, b, c];
                            }
                        }
                        if self.read_common_tangents(id, lines) {
                            if let Some(named) = named {
                                changed_orders.push(
                                    crate::script::saved::Property::CommonTangents {
                                        label: self.label(named).to_owned(),
                                        lines: Box::new(lines),
                                    },
                                );
                            }
                        }
                    }
                    continue;
                }
            };
            let Def::IntersectConics(d) = self.def(id) else {
                continue;
            };
            let Some(slot) = self.conic_intersection_slot(id.0) else {
                continue;
            };
            let d = d.with_saved_slots_from(order);
            let mut state = d.create(self, None, self.continuous_conic_intersections);
            let value = state.value(d, self).unwrap_or(Value::Undefined);
            self.conic_intersections[slot].1 = state;
            if !self.values[id.0].identical(&value) {
                self.values[id.0] = value;
                self.propagate(id);
            }
        }
        changed_orders
    }

    /// The reference updates every algorithm once more after it has read a
    /// file (`MyXMLio`), which fixes the slots of two conics. Returns whether
    /// there are any.
    pub fn settle_conic_intersections(&mut self) -> bool {
        for slot in 0..self.conic_intersections.len() {
            let id = Id(self.conic_intersections[slot].0);
            let Def::IntersectConics(d) = self.def(id) else {
                continue;
            };
            let mut state = std::mem::take(&mut self.conic_intersections[slot].1);
            state.settle();
            let value = state.value(d, self).unwrap_or(Value::Undefined);
            self.conic_intersections[slot].1 = state;
            if !self.values[id.0].identical(&value) {
                self.values[id.0] = value;
                self.propagate(id);
            }
        }
        !self.conic_intersections.is_empty()
    }

    /// One command has four slots, including contacts with no label.
    /// Use the saved coefficients of the complete group together.
    pub fn common_tangent_order(
        &self,
        id: Id,
        saved: impl Fn(&str) -> Option<[f64; 3]>,
    ) -> Option<crate::script::saved::Property> {
        self.common_tangent_slot(id.0)?;
        let mut lines = [[f64::NAN; 3]; 4];
        let mut found = false;
        for slot in self.output_slots(id)? {
            let Def::Lines(LineDef::CommonTangent(d)) = self.def(slot) else {
                continue;
            };
            if let Some(line) = saved(self.label(slot)) {
                lines[usize::from(d.which)] = line;
                found = true;
            } else if let Value::Line { a, b, c } = self.value(slot) {
                // Slots without an XML element keep the values produced
                // while constructing the command.
                lines[usize::from(d.which)] = [a, b, c];
            }
        }
        found.then(|| crate::script::saved::Property::CommonTangents {
            label: self.label(id).to_owned(),
            lines: Box::new(lines),
        })
    }

    /// For an importer checking a newly made command in a disposable
    /// construction. Readers in the file were computed on the saved
    /// contacts. The live document reads their order anew instead.
    pub fn check_common_tangent_places(
        &mut self,
        id: Id,
        matches: impl Fn(&str, Value) -> bool,
    ) -> bool {
        let Def::Lines(LineDef::CommonTangent(d)) = self.def(id) else {
            return false;
        };
        let Some(slots) = self.output_slots(id) else {
            return false;
        };
        if slots
            .iter()
            .all(|&slot| matches(self.label(slot), self.value(slot)))
        {
            return true;
        }
        if slots
            .iter()
            .any(|&slot| self.children(slot).next().is_some())
        {
            return false;
        }
        let Some(lines) = d.saved_lines(self, |lines| {
            slots.iter().all(|&slot| {
                let Def::Lines(LineDef::CommonTangent(output)) = self.def(slot) else {
                    return false;
                };
                matches(self.label(slot), lines[usize::from(output.which)])
            })
        }) else {
            return false;
        };
        for slot in slots {
            if let Def::Lines(LineDef::CommonTangent(output)) = self.def(slot) {
                self.values[slot.0] = lines[usize::from(output.which)];
            }
        }
        true
    }

    /// Reverting a failed operation does not run the file reader. In
    /// particular the duplicate inner contact of touching circles stays
    /// unnamed and retains the permutation reached by the original drag.
    fn rollback_common_tangents(&mut self, owner: Id, saved: [Option<SavedContact>; 4]) {
        let mut changed = Vec::new();
        for output in self.output_slots(owner).unwrap_or_default() {
            let Def::Lines(LineDef::CommonTangent(d)) = self.def(output) else {
                continue;
            };
            let Some(contact) = saved[usize::from(d.which)] else {
                continue;
            };
            let slot = self.common_tangent_slot(output.0).expect("common tangent");
            self.common_tangents[slot].1 = contact.restore(self, d);
            if !self.values[output.0].identical(&contact.line) {
                self.values[output.0] = contact.line;
                changed.push(output);
            }
        }
        self.propagate_outputs(&changed);
    }

    pub(crate) fn read_common_tangents(&mut self, id: Id, lines: [[f64; 3]; 4]) -> bool {
        if self.common_tangent_slot(id.0).is_none() {
            return false;
        }
        let Def::Lines(LineDef::CommonTangent(command)) = self.def(id) else {
            return false;
        };
        let (state, values) = command.read(self, lines);
        let mut different_order = false;
        // A command restores all its lines together. Set every value
        // before any of their readers run or an empty slot gets a label.
        let mut changed = Vec::new();
        for output in self.output_slots(id).unwrap_or_default() {
            if let Def::Lines(LineDef::CommonTangent(d)) = self.def(output) {
                let slot = self.common_tangent_slot(output.0).expect("common tangent");
                let previous = &mut self.common_tangents[slot].1;
                // A reload can reset the helper's solver history even
                // while every visible line and slot remains unchanged.
                different_order |= !previous.same_history(&state);
                *previous = state.clone();
                let value = values[usize::from(d.which)];
                if !self.values[output.0].identical(&value) {
                    self.values[output.0] = value;
                    changed.push(output);
                }
            }
        }
        self.publish_common_tangents(&changed);
        different_order || !changed.is_empty()
    }

    /// On a journal rebuild a command whose constants changed continues
    /// on the old contact branches. In particular its first intersection
    /// may have appeared only after a drag, before the constants changed.
    fn carry_common_tangents_from(&mut self, old: &Construction, names: &tangent_pairs::Names) {
        for index in 0..self.common_tangents.len() {
            let owner = Id(self.common_tangents[index].0);
            if self.output_owner(owner).is_some() {
                continue;
            }
            let Some(outputs) = self.output_slots(owner) else {
                continue;
            };
            let Some(previous) = outputs.iter().find_map(|&id| {
                let label = self.label(id);
                if label.starts_with('\0') {
                    return None;
                }
                self.counterpart(id.0, old, names)
                    .and_then(|id| old.output_slots(id))
            }) else {
                continue;
            };
            let mut changed = Vec::new();
            for id in outputs {
                let Def::Lines(LineDef::CommonTangent(d)) = self.def(id) else {
                    continue;
                };
                let Some(&prior) = previous.iter().find(|&&prior| {
                    let Def::Lines(LineDef::CommonTangent(saved)) = old.def(prior) else {
                        return false;
                    };
                    d.which == saved.which
                        && self.counterpart(d.first.0, old, names) == Some(saved.first)
                        && self.counterpart(d.second.0, old, names) == Some(saved.second)
                }) else {
                    continue;
                };
                let Some(slot) = old.common_tangent_slot(prior.0) else {
                    continue;
                };
                let mut state = old.common_tangents[slot].1.clone();
                let value = state.update(self, d).unwrap_or(Value::Undefined);
                let slot = self.common_tangent_slot(id.0).expect("common tangent");
                self.common_tangents[slot].1 = state;
                if !self.values[id.0].identical(&value) {
                    self.values[id.0] = value;
                    changed.push(id);
                }
            }
            self.publish_common_tangents(&changed);
        }
    }

    fn publish_common_tangents(&mut self, changed: &[Id]) {
        for &output in changed {
            self.publish_output_label(output);
        }
        self.propagate_outputs(changed);
    }

    fn common_tangent_slot(&self, i: usize) -> Option<usize> {
        self.common_tangents
            .binary_search_by_key(&i, |&(owner, _)| owner)
            .ok()
    }

    #[inline(never)]
    fn update_common_tangent(&mut self, i: usize, d: CommonTangentDef) -> bool {
        let slot = self.common_tangent_slot(i).expect("common tangent state");
        let mut state = std::mem::take(&mut self.common_tangents[slot].1);
        let value = state.update(self, d).unwrap_or(Value::Undefined);
        self.common_tangents[slot].1 = state;
        let changed = !value.identical(&self.values[i]);
        self.values[i] = value;
        changed
    }

    fn create_conic_intersection(&self, d: PairDef) -> PairState {
        let previous = d
            .previous(self)
            .and_then(|id| self.conic_intersection_slot(id.0))
            .map(|slot| &self.conic_intersections[slot].1);
        let key = (d.first, d.second);
        let literal = self
            .indexed_circles
            .get(&key)
            .map(|(_, state)| state.as_ref());
        let mut state = d.create(
            self,
            previous.or(literal),
            self.continuous_conic_intersections,
        );
        // Literal indexes apply the restored swap at lookup. The first
        // numeric selector of the pair takes the swapped slots over once.
        if previous.is_none()
            && !d.has_saved_slots()
            && self.intersection_swaps.contains(&key)
            && self.construction_children(d.first).any(|id| {
                matches!(self.def(id), Def::IntersectCircles { c1, c2, .. } if (c1, c2) == key)
            })
        {
            state.swap_circle_slots();
        }
        state
    }

    pub(crate) fn preview_conic_intersection(&self, d: PairDef) -> Option<Value> {
        let d = d.oriented(self);
        self.create_conic_intersection(d).value(d, self)
    }

    #[inline(never)]
    fn update_conic_intersection(
        &mut self,
        i: usize,
        d: PairDef,
        refresh_definitions: bool,
    ) -> bool {
        let Some(slot) = self.conic_intersection_slot(i) else {
            return false;
        };
        // The latest output carries the parent solver state. This also lets
        // an indexed output added after the full intersection initialize the
        // parent's permutation. Removing it on rollback leaves the earlier
        // parent state intact.
        let latest = d
            .previous(self)
            .and_then(|id| self.conic_intersection_slot(id.0))
            .unwrap_or(slot);
        let mut parent = std::mem::take(&mut self.conic_intersections[latest].1);
        parent.refresh(d, self, self.continuous_conic_intersections);
        if refresh_definitions {
            parent.refresh_definition(d, self);
        }
        let new = if latest == slot {
            parent.value(d, self)
        } else {
            let mut output = parent.for_output(&self.conic_intersections[slot].1);
            let value = output.value(d, self);
            self.conic_intersections[slot].1 = output;
            value
        }
        .unwrap_or(Value::Undefined);
        self.conic_intersections[latest].1 = parent;
        let changed = !new.identical(&self.values[i]);
        self.values[i] = new;
        changed
    }

    /// Saves the branch history of a line/conic intersection or tangent.
    /// Replaying a script at different initial positions can choose other
    /// slots from the same geometric solutions.
    pub fn intersection_state(&self, id: Id) -> Option<IntersectionState> {
        let def = *self.defs.get(id.0)?;
        let history = if let Some(d) = TangentDef::of(def) {
            let slot = self.tangent_slot(id.0)?;
            IntersectionHistory::Tangent(
                d,
                self.tangent_outputs[self.tangent_outputs[slot].helper].state,
            )
        } else {
            let d = match def {
                Def::IntersectLineConic(d) => d,
                _ => LineConicDef::from_indexed(def)?,
            };
            let slot = self.line_conic_slot(id.0)?;
            let mut state = self.line_conic_outputs[self.line_conic_pairs[&d.key()]].state;
            state.set_nearest(self.line_conic_outputs[slot].state.nearest());
            IntersectionHistory::LineConic(d, state)
        };
        Some(IntersectionState(history))
    }

    /// Restores the branch history of an output rebuilt from the same
    /// definition. The solver evaluates the current operands again.
    pub fn restore_intersection_state(
        &mut self,
        id: Id,
        state: IntersectionState,
    ) -> Result<usize, Error> {
        let target = self.intersection_state(id).ok_or(Error::UnknownObject)?;
        if !state.same_definition(target) {
            return Err(Error::NotFree(self.labels[id.0].clone()));
        }
        let value = match (state.0, target.0) {
            (
                IntersectionHistory::LineConic(_, mut state),
                IntersectionHistory::LineConic(d, _),
            ) => {
                let slot = self.line_conic_slot(id.0).expect("line/conic output");
                let latest = self.line_conic_pairs[&d.key()];
                let value = state.restore(d, self);
                self.line_conic_outputs[slot]
                    .state
                    .set_nearest(state.nearest());
                state.set_nearest(self.line_conic_outputs[latest].state.nearest());
                self.line_conic_outputs[latest].state = state;
                value
            }
            (IntersectionHistory::Tangent(_, mut state), IntersectionHistory::Tangent(d, _)) => {
                let slot = self.tangent_slot(id.0).expect("tangent output");
                let helper = self.tangent_outputs[slot].helper;
                state.restore(self, d);
                self.tangent_outputs[helper].state = state;
                state.value(d)
            }
            _ => return Err(Error::NotFree(self.labels[id.0].clone())),
        };
        let value = value.unwrap_or(Value::Undefined);
        if value.identical(&self.values[id.0]) {
            return Ok(0);
        }
        self.values[id.0] = value;
        Ok(self.propagate(id))
    }

    fn tangent_slot(&self, i: usize) -> Option<usize> {
        self.tangent_outputs
            .binary_search_by_key(&i, |output| output.owner)
            .ok()
    }

    fn add_tangent_output(&mut self, id: Id, d: TangentDef, owner: Option<Id>) -> Value {
        let slot = self.tangent_outputs.len();
        let helper = owner
            .filter(|owner| {
                TangentDef::of(self.defs[owner.0]).is_some_and(|other| other.same_algorithm(d))
            })
            .and_then(|owner| self.tangent_slot(owner.0))
            .map_or(slot, |owner| self.tangent_outputs[owner].helper);
        let mut state = TangentState::default();
        let value = if helper == slot {
            state.refresh(self, d, self.continuous_conic_intersections);
            state.value(d)
        } else {
            self.tangent_outputs[helper].state.value(d)
        };
        self.tangent_outputs.push(TangentOutput {
            owner: id.0,
            helper,
            state,
        });
        value.unwrap_or(Value::Undefined)
    }

    pub(crate) fn tangent_contact(&self, line: Id, conic: Id) -> Option<algo::intersect::Pt> {
        let d = TangentDef::of(*self.defs.get(line.0)?)?;
        if d.conic != conic {
            return None;
        }
        let slot = self.tangent_slot(line.0)?;
        let mut state = self.tangent_outputs[self.tangent_outputs[slot].helper].state;
        state.refresh(self, d, self.continuous_conic_intersections);
        Some(state.contact(d))
    }

    #[inline(never)]
    fn update_tangent(&mut self, i: usize, d: TangentDef) -> bool {
        let slot = self.tangent_slot(i).expect("tangent output");
        let helper = self.tangent_outputs[slot].helper;
        let mut state = self.tangent_outputs[helper].state;
        let before = state;
        state.refresh(self, d, self.continuous_conic_intersections);
        // The order of the two tangents depends on the positions at the step
        // that defines the pair and at the next one.
        self.last_update_requires_replay |= state.settled_since(before);
        let new = state.value(d).unwrap_or(Value::Undefined);
        self.tangent_outputs[helper].state = state;
        let changed = !new.identical(&self.values[i]);
        self.values[i] = new;
        changed
    }

    fn line_conic_slot(&self, i: usize) -> Option<usize> {
        self.line_conic_outputs
            .binary_search_by_key(&i, |output| output.owner)
            .ok()
    }

    pub(crate) fn preview_line_conic(&self, d: LineConicDef) -> Option<Value> {
        let mut state = self.line_conic_pairs.get(&d.key()).map_or_else(
            || LineConicState::create(d, self, None, self.continuous_conic_intersections),
            |&slot| self.line_conic_outputs[slot].state,
        );
        state.refresh(d, self, self.continuous_conic_intersections, false);
        state.value(d, self)
    }

    fn add_line_conic_output(&mut self, id: Id, d: LineConicDef) -> Value {
        let prior = self.line_conic_pairs.get(&d.key()).copied();
        let mut state = LineConicState::create(
            d,
            self,
            prior.map(|slot| self.line_conic_outputs[slot].state),
            self.continuous_conic_intersections,
        );
        state.label_output(d);
        let value = state.value(d, self).unwrap_or(Value::Undefined);
        self.line_conic_pairs
            .insert(d.key(), self.line_conic_outputs.len());
        self.line_conic_outputs.push(LineConicOutput {
            owner: id.0,
            key: d.key(),
            prior,
            state,
        });
        value
    }

    #[inline(never)]
    fn update_line_conic(&mut self, i: usize, d: LineConicDef, redefined: bool) -> bool {
        let slot = self.line_conic_slot(i).expect("line/conic output");
        let latest = self.line_conic_pairs[&d.key()];
        let mut state = self.line_conic_outputs[latest].state;
        if redefined && self.kind(d.line) == Kind::Line && self.kind(d.conic) == Kind::Circle {
            state.restore_order(self.intersection_swaps.contains(&d.key()));
        }
        state.refresh(d, self, self.continuous_conic_intersections, redefined);
        let nearest = state.nearest();
        state.set_nearest(self.line_conic_outputs[slot].state.nearest());
        let new = state.value(d, self).unwrap_or(Value::Undefined);
        if slot != latest {
            self.line_conic_outputs[slot]
                .state
                .set_nearest(state.nearest());
            state.set_nearest(nearest);
        }
        self.line_conic_outputs[latest].state = state;
        let changed = !new.identical(&self.values[i]);
        self.values[i] = new;
        changed
    }

    /// Recomputes the state of the point on a path `i`; tells whether its
    /// children must follow: whether the state changed, bit for bit. Out of
    /// line like [`Self::update_expr`].
    #[inline(never)]
    fn update_path(&mut self, i: usize, d: PathDef) -> bool {
        let Some(slot) = self.path_slot(i) else {
            return false;
        };
        if let PathDef::On { path } | PathDef::OnParam { path, .. } = d {
            self.unmeasured_paths.remove(&path);
        }
        let new = d.update(self, &self.paths[slot].1);
        if new.same(&self.paths[slot].1) {
            return false;
        }
        self.paths[slot].1 = new;
        self.values[i] = self.store_point_coordinates(i, PathDef::value(&new));
        true
    }

    /// Recomputes the record of the arc or sector `i`; tells whether its
    /// children must follow: whether the record changed or is undefined.
    /// Out of line like [`Self::update_expr`].
    #[inline(never)]
    fn update_arc(&mut self, i: usize, d: ArcDef, rebuild: bool) -> bool {
        let Some(slot) = self.arc_slot(i) else {
            return false;
        };
        let new = d.record(self, (!rebuild).then_some(&self.arcs[slot].1));
        if new.same(&self.arcs[slot].1) {
            // A point can be placed directly on an undefined arc. Its next
            // AlgoPointOnPath update clears it even when the arc stays undefined.
            return !new.defined;
        }
        self.last_update_requires_replay |=
            !new.defined || !new.is_curved() || new.endpoint_parameters_changed(&self.arcs[slot].1);
        self.arcs[slot].1 = new;
        self.values[i] = algo::arc::value(d.kind() == Kind::Sector, &new);
        true
    }

    /// Recomputes the calculus object `i`; tells whether its children
    /// must follow. A function always counts as changed, like an
    /// expression function (see `expr::store`).
    pub(crate) fn update_calculus(&mut self, i: usize, d: &CalculusDef) -> bool {
        let Some(slot) = self.calculus_slot(i) else {
            return false;
        };
        let (value, mut record) = algo::calculus::refresh(self, d);
        record
            .cas_orders
            .clone_from(&self.calculus[slot].1.cas_orders);
        record.remember_derivative_order(self, d);
        let record = self.fit_calculus_record(Some(slot), record);
        self.values[i] = capped(d, &record, value);
        self.calculus[slot].1 = record;
        self.queue_parsed_inputs(Id(i), Def::Calculus(*d));
        true
    }

    /// Keeps the records of the construction within
    /// `algo::calculus::MAX_RECORD_NODES`: a record that would cross the
    /// bound together with the records of the other objects is left empty,
    /// which makes its object undefined until an update lets it fit.
    /// `slot` is the record's slot, `None` for a new object.
    fn fit_calculus_record(&mut self, slot: Option<usize>, mut record: CalcRecord) -> CalcRecord {
        let old = slot.map_or(0, |slot| self.calculus[slot].1.size());
        let size = record.size();
        let others = self.calculus_nodes - old;
        if others.saturating_add(size) > algo::calculus::MAX_RECORD_NODES {
            return algo::calculus::empty_record();
        }
        self.calculus_nodes = others + size;
        if let Some(tree) = &mut record.tree {
            tree.grows = true;
        }
        record
    }

    /// Recomputes the equation object `i` from its coefficients; tells
    /// whether its children must follow: whether any coefficient changed,
    /// bit for bit, its display uses the original expression sides, or a
    /// function can expand the original right-hand side of the equation.
    /// A conic is classified again from its record, as
    /// `AlgoDependentConic.compute` calls `setCoeffs`. Out of line like
    /// [`Self::update_expr`].
    #[inline(never)]
    fn update_equation(&mut self, i: usize, d: EquationDef) -> bool {
        let prev = if d.is_conic() {
            self.conic_slot(i)
                .map(|slot| self.conics[slot].1)
                .unwrap_or_default()
        } else {
            ConicData::new()
        };
        let (changed, value, record) = crate::expr::equation::recompute(self, d, prev);
        let user_form =
            if let Some((EquationForm::User, revision)) = self.equation_forms.get_mut(&Id(i)) {
                *revision = revision.wrapping_add(1);
                true
            } else {
                false
            };
        if !changed {
            return user_form || self.equations[d.index as usize].1.has_explicit_body;
        }
        if let Some(record) = record {
            self.last_update_requires_replay |= self.continuous();
            if let Some(slot) = self.conic_slot(i) {
                self.conics[slot].1 = record;
            }
        }
        self.values[i] = value;
        true
    }

    pub(crate) fn add_frozen_arc(&mut self, label: &str, record: ArcData) -> Result<Id, Error> {
        let sector = record.sector;
        let id = self.add(label, Def::Arc(ArcDef::Frozen { sector }))?;
        let slot = self.arc_slot(id.0).expect("arc record was just added");
        self.arcs[slot].1 = record;
        self.values[id.0] = algo::arc::value(sector, &record);
        Ok(id)
    }

    /// Where the record of object `i` is kept in `arcs`.
    fn arc_slot(&self, i: usize) -> Option<usize> {
        self.arcs.binary_search_by_key(&i, |&(owner, _)| owner).ok()
    }

    /// The slot of the calculus record of object `i`, if it has one.
    pub(crate) fn calculus_slot(&self, i: usize) -> Option<usize> {
        self.calculus
            .binary_search_by_key(&i, |&(owner, _)| owner)
            .ok()
    }

    /// The calculus record of object `id`: the tree its function value
    /// samples, or the elements of its coefficient list. `None` for any
    /// other object.
    pub(crate) fn calculus_record(&self, id: Id) -> Option<&CalcRecord> {
        let id = match self.defs.get(id.0) {
            Some(Def::Expr(_)) => expr::copied_object(self, id)?,
            _ => id,
        };
        self.calculus_slot(id.0).map(|slot| &self.calculus[slot].1)
    }

    /// The record of the arc or sector `id`: its conic, the range of its
    /// parameter and its measures. `None` for any other object.
    pub fn arc(&self, id: Id) -> Option<ArcData> {
        // `Element(list, n)` of an arc or sector a walk made; a named one is
        // the conditional source below
        if let Some(Def::Expr(d)) = self.defs.get(id.0) {
            if matches!(d.kind(), Kind::Arc | Kind::Sector) {
                if let Some(part) = expr::element_slot(self, id).and_then(|slot| slot.part()) {
                    return Some(part.conditional_copy());
                }
            }
        }
        let source = self.conditional_source(id)?;
        if let Some((local, output)) = self.tool_source(source) {
            return local.arc(output);
        }
        if let Some(arc) = self.copied_arc(source) {
            return Some(arc);
        }
        let Def::Arc(d) = self.defs.get(source.0)? else {
            return None;
        };
        if !d.has_record() {
            return None;
        }
        let arc = self.arcs[self.arc_slot(source.0)?].1;
        Some(if source == id {
            arc
        } else {
            arc.conditional_copy()
        })
    }

    /// Where the state of object `i` is kept in `paths`.
    fn path_slot(&self, i: usize) -> Option<usize> {
        self.paths
            .binary_search_by_key(&i, |&(owner, _)| owner)
            .ok()
    }

    /// The circle that `id` still holds while its circle command leaves
    /// the last record in place (`GeoConicND` keeps the half axes,
    /// midpoint and type and only clears `defined`). `None` for a defined
    /// circle, for one that never had a record and for other objects.
    pub(crate) fn circle_record(&self, id: Id) -> Option<ConicData> {
        let slot = self.circle_records.partition_point(|&(o, _)| o < id.0);
        match self.circle_records.get(slot) {
            Some(&(owner, (cx, cy, r))) if owner == id.0 => Some(ConicData::circle(cx, cy, r)),
            _ => None,
        }
    }

    /// A circle whose Cartesian centre is infinite still has a defined
    /// reference value, even though the kernel cannot draw its geometry.
    pub(crate) fn has_infinite_circle_center(&self, id: Id) -> bool {
        self.infinite_circle_center(id).is_some()
    }

    pub(crate) fn infinite_circle_center(&self, id: Id) -> Option<(f64, f64)> {
        let (x, y, r) = algo::circle::invalid_record(self, self.def(id))?;
        ((x.is_infinite() || y.is_infinite()) && !r.is_nan()).then_some((x, y))
    }

    /// Keeps the record of a circle command for [`Self::circle_record`],
    /// before `new` replaces the value of object `i`.
    fn keep_circle_record(&mut self, i: usize, def: Def, new: Value, rebuilt: bool) -> bool {
        if new.is_defined() {
            return !self.values[i].is_defined()
                && matches!(new, Value::Circle { .. })
                && self.forget_circle_record(i);
        }
        if let Some(record) = algo::circle::invalid_record(self, def) {
            return self.store_circle_record(i, record);
        }
        match algo::circle::keeps_record(self, def) {
            None => false,
            Some(false) => self.forget_circle_record(i),
            Some(true) if rebuilt => self.forget_circle_record(i),
            Some(true) => match self.values[i] {
                Value::Circle { cx, cy, r } => self.store_circle_record(i, (cx, cy, r)),
                _ => false,
            },
        }
    }

    fn store_circle_record(&mut self, i: usize, record: (f64, f64, f64)) -> bool {
        match self
            .circle_records
            .binary_search_by_key(&i, |&(owner, _)| owner)
        {
            Ok(slot) => {
                let (x, y, r) = self.circle_records[slot].1;
                if (x.to_bits(), y.to_bits(), r.to_bits())
                    == (record.0.to_bits(), record.1.to_bits(), record.2.to_bits())
                {
                    return false;
                }
                self.circle_records[slot].1 = record;
            }
            Err(slot) => self.circle_records.insert(slot, (i, record)),
        }
        true
    }

    /// Reading all objects expands each dependent condition again.
    pub fn reset_graph_guards(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.paths.len() {
            let at = self.paths[i].0;
            if let Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) = self.defs[at] {
                if self.kind(path) == Kind::Function {
                    changed |= expr::restore_guard(self, path);
                }
            }
        }
        changed
    }

    /// A movable point on a conditional graph reads undefined
    /// coordinates at x = 0 (GeoFunction.pointChanged, TRAC-3494).
    pub fn conditional_graph(&self, id: Id) -> bool {
        self.kind(id) == Kind::Function && expr::conditional_graph(self, id)
    }

    fn undefined_graph_path(&self, id: Id) -> Option<Id> {
        let Def::Path(PathDef::On { path }) = self.defs[id.0] else {
            return None;
        };
        (!self.stored_value(id).is_defined() && self.conditional_graph(path)).then_some(path)
    }

    /// A ClosestPoint whose saved coordinates select the seed when reading.
    pub fn curve_projection(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Point(PointDef::Closest { path, .. }) if self.kind(path)==Kind::Curve)
    }

    /// Outputs reprojected from the saved coordinates on file loading.
    pub fn path_projections(&self) -> impl Iterator<Item = Id> + '_ {
        let curves = self
            .closest_path_parameters
            .keys()
            .copied()
            .map(Id)
            .filter(|&id| self.exists(id) && self.curve_projection(id));
        curves.chain(self.paths.iter().filter_map(|&(i, _)| {
            (self.exists(Id(i)) && self.undefined_graph_path(Id(i)).is_some()).then_some(Id(i))
        }))
    }

    /// On load, GeoPoint.setCoords projects the saved position after
    /// construction and before AlgoClosestPoint recomputes the output.
    /// This can select another minimum when several are equidistant.
    pub fn reset_path_projections(&mut self) -> bool {
        let projections: Vec<_> = self.path_projections().collect();
        if projections.is_empty() {
            return false;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for id in projections {
            if let Some(path) = self.undefined_graph_path(id) {
                expr::simplify_guard(self, path);
                let slot = self.path_slot(id.0).expect("graph path");
                let state = PathState::saved(self, path, 0., 0., None);
                self.paths[slot].1 = state;
                self.values[id.0] = PathDef::value(&state);
                self.enqueue_updated_children(id, &mut dirty, false, None);
            } else {
                let seed = self
                    .point(id)
                    .and_then(|saved| self.curve_projection_seed(id, saved));
                self.closest_path_parameters.remove(&id.0);
                if let Some(t) = seed {
                    self.closest_path_parameters.insert(id.0, t);
                }
                dirty.insert(self.evaluation_rank(id));
            }
        }
        self.propagate_dirty(dirty, 0);
        true
    }

    /// Reloading an undo snapshot rebuilds circles from the current inputs.
    /// A setter that returns early in that state has no earlier circle to keep.
    pub fn reset_circle_records(&mut self) -> bool {
        if self.circle_records.is_empty() {
            return false;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        let mut changed = false;
        let mut records = std::mem::take(&mut self.circle_records);
        records.retain_mut(|(i, record)| {
            let fresh = algo::circle::invalid_record(self, self.defs[*i]);
            if let Some(fresh) = fresh {
                if record.0.to_bits() == fresh.0.to_bits()
                    && record.1.to_bits() == fresh.1.to_bits()
                    && (record.2.to_bits() == fresh.2.to_bits()
                        || (record.2.is_nan() && fresh.2.is_nan()))
                {
                    return true;
                }
                *record = fresh;
            }
            changed = true;
            for child in self.children[*i].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
            fresh.is_some()
        });
        self.circle_records = records;
        self.propagate_dirty(dirty, 0);
        changed
    }

    /// Reloading an undo snapshot creates fresh arc records in dependency order.
    pub fn reset_arc_records(&mut self) -> bool {
        if self.arcs.is_empty() {
            return false;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for &(i, _) in &self.arcs {
            dirty.insert(self.evaluation_rank(Id(i)));
        }
        self.propagate_dirty_with(dirty, 0, Propagation::Reload);
        true
    }

    /// Equation types that an undo snapshot will read from its expression
    /// tags. A newly entered polynomial can change class with its degree.
    pub fn unsaved_equation_types(&self) -> Vec<(Id, Kind)> {
        self.implicit_curves.iter().enumerate().filter_map(|(index, (owner, record))| {
            (record.accepts_equation_type() && record.preferred_kind.is_none()
                && matches!(self.defs.get(*owner), Some(Def::ImplicitCurve(i)) if *i as usize == index)
                && !self.label(Id(*owner)).starts_with('\0'))
                .then_some((Id(*owner), record.kind))
        }).collect()
    }

    /// MyXMLHandler sets a preferred degree on a saved equation. Subsequent
    /// changes of a coefficient retain the saved class. A previously refused
    /// change of class may now supply coefficients to the existing readers.
    pub fn restore_equation_type(&mut self, id: Id, kind: Kind) -> bool {
        let Some(Def::ImplicitCurve(index)) = self.defs.get(id.0).copied() else {
            return false;
        };
        let record = &self.implicit_curves[index as usize].1;
        if !matches!(kind, Kind::Line | Kind::Conic | Kind::ImplicitCurve)
            || !record.accepts_equation_type()
            || record.preferred_kind.is_some()
            || (kind != record.kind && self.children(id).next().is_some())
        {
            return false;
        }
        let refresh = kind != record.kind || !self.value(id).is_defined();
        self.implicit_curves[index as usize].1.preferred_kind = Some(kind);
        if refresh {
            let mut dirty = std::mem::take(&mut self.dirty);
            dirty.fit(self.len());
            dirty.insert(self.evaluation_rank(id));
            self.propagate_dirty(dirty, 0);
        }
        true
    }

    /// The functions whose parameter a new read would change.
    pub fn rebound_command_readers(&self) -> Result<Vec<Id>, String> {
        let end = expr::deadline_from(expr::work_done());
        let refused = expr::shared_work_refusals();
        let pending = expr::with_work_deadline(end, || {
            self.ids()
                .filter(|&id| {
                    self.kind(id) == Kind::Function
                        && matches!(self.def(id), Def::Expr(d) if expr::rebinds_on_read(self, d))
                })
                .collect()
        });
        if expr::work_done() > end || expr::shared_work_refusals() != refused {
            return Err("function variable check exceeds the replay work budget".into());
        }
        Ok(pending)
    }

    /// Deleting a reader leaves the last arguments of the remaining
    /// functions in place. A subsequent undo or redo reads them anew.
    pub fn keep_function_calls_on_delete(&mut self, old: &Construction) {
        expr::keep_function_calls_on_delete(self, old);
    }

    /// Does re-evaluating the complete construction restore the original
    /// order of calls that supplied extra coordinates to a function?
    pub fn function_calls_out_of_order(&self) -> bool {
        expr::calls_out_of_order(self)
    }

    /// On file read, a function made from a nested command binds its
    /// variable again. Its source may have a new parameter since creation.
    pub fn reset_command_variables(&mut self) -> Result<bool, String> {
        const MAX_REPLAY_SCAN_SLOTS: usize = 1_000_000;
        let slots = self.saved_variable_reset_slots.saturating_add(self.len());
        if slots > MAX_REPLAY_SCAN_SLOTS {
            return Err("function variable resets exceed the replay work budget".into());
        }
        self.saved_variable_reset_slots = slots;
        let end = expr::deadline_from(expr::work_done());
        let refused = expr::shared_work_refusals();
        let changed = expr::with_work_deadline(end, || self.restore_function_parameters());
        if expr::work_done() > end || expr::shared_work_refusals() != refused {
            return Err("function variable resets exceed the replay work budget".into());
        }
        Ok(changed)
    }

    fn restore_function_parameters(&mut self) -> bool {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        let mut changed = false;
        // An edited source can follow a dependent in storage.
        for rank in 0..self.len() {
            let i = self.evaluation_id(rank);
            if let Def::Expr(d) = self.defs[i] {
                if expr::reset_command_variable(self, d) {
                    for child in self.children(Id(i)) {
                        dirty.insert(self.evaluation_rank(child));
                    }
                    changed = true;
                }
            }
        }
        if changed {
            self.propagate_dirty(dirty, 0);
        } else {
            self.dirty = dirty;
        }
        expr::reset_call_order(self) || changed
    }

    pub(crate) fn update_cas_readers(&mut self, source: Id) {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for reader in self.children(source) {
            if matches!(self.def(reader), Def::Calculus(_)) {
                dirty.insert(self.evaluation_rank(reader));
            }
        }
        self.propagate_dirty(dirty, 0);
    }

    /// Reloading an undo snapshot creates Transpose outputs with fresh flags.
    pub fn reset_transpose_flags(&mut self) -> bool {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        let mut changed = false;
        for (i, &def) in self.defs.iter().enumerate() {
            if matches!(def, Def::Expr(d) if expr::reset_transpose_flags(self, d)) {
                dirty.insert(self.evaluation_rank(Id(i)));
                changed = true;
            }
        }
        if changed {
            self.propagate_dirty(dirty, 0);
        } else {
            self.dirty = dirty;
        }
        changed
    }

    /// A saved reset scans the whole construction. Bound the total number of
    /// slots it can scan during a replay, even if it finds no transform.
    pub fn apply_saved_transform_reset(&mut self) -> Result<bool, String> {
        const MAX_REPLAY_SCAN_SLOTS: usize = 1_000_000;
        let slots = self.saved_transform_reset_slots.saturating_add(self.len());
        if slots > MAX_REPLAY_SCAN_SLOTS {
            return Err("transform output resets exceed the replay work budget".into());
        }
        self.saved_transform_reset_slots = slots;
        Ok(self.reset_transform_outputs())
    }

    /// Undefined First and Last results hold their last function copies
    /// only until their algorithms are rebuilt from the XML.
    pub fn retains_function_copies(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Expr(d) if expr::has_retained_functions(self, d))
    }

    fn clear_retained_functions(&mut self, id: Id, d: expr::ExprDef, dirty: &mut DirtySet) {
        if expr::reset_retained_functions(self, d) {
            // The list remains undefined, so the usual value comparison
            // would miss a fold that reads its previous elements.
            for child in self.children(id) {
                dirty.insert(self.evaluation_rank(child));
            }
        }
    }

    /// A table may be reading unused slots of a histogram that shrank.
    pub fn retains_histogram_rows(&self, id: Id) -> bool {
        matches!(self.chart(id).and_then(|chart| chart.frequency.as_ref()),
            Some(algo::charts::FrequencySource::Histogram(h)) if h.retains_rows())
    }

    fn clear_histogram_rows(&mut self, id: Id, dirty: &mut DirtySet) -> bool {
        let Some(chart) = self.charts.get_mut(&id) else {
            return false;
        };
        let Some(algo::charts::FrequencySource::Histogram(h)) = &mut chart.frequency else {
            return false;
        };
        if !h.retains_rows() {
            return false;
        }
        h.reset();
        chart.bump_revision();
        for child in self.children(id) {
            dirty.insert(self.evaluation_rank(child));
        }
        true
    }

    /// Recompute readers of transient list elements and frequency tables
    /// on an export copy, using a single pass in dependency order.
    pub fn reset_list_outputs_for_export(&mut self) -> bool {
        self.reset_list_outputs(false)
    }

    /// Reloading an undo snapshot starts each list operation with fresh outputs.
    fn reset_transform_outputs(&mut self) -> bool {
        self.reset_list_outputs(true)
    }

    fn reset_list_outputs(&mut self, transforms: bool) -> bool {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        let mut cleared = false;
        for i in 0..self.len() {
            let def = self.defs[i];
            if let Def::Expr(d) = def {
                self.clear_retained_functions(Id(i), d, &mut dirty);
                if (transforms && expr::reset_transform_outputs(self, d))
                    || expr::initial_frequency_table(self, d)
                {
                    dirty.insert(self.evaluation_rank(Id(i)));
                }
            } else if matches!(def, Def::Chart(_)) {
                cleared |= self.clear_histogram_rows(Id(i), &mut dirty);
            }
        }
        if dirty.len == 0 {
            self.dirty = dirty;
            return cleared;
        }
        self.propagate_dirty(dirty, 0);
        true
    }

    fn forget_circle_record(&mut self, i: usize) -> bool {
        if let Ok(slot) = self
            .circle_records
            .binary_search_by_key(&i, |&(owner, _)| owner)
        {
            self.circle_records.remove(slot);
            true
        } else {
            false
        }
    }

    /// The state of the point on a path `id` (made by `Point(path)` or
    /// `Point(path, t)`): it depends on how the point was moved, so a
    /// construction built again from the definitions gets it back only with
    /// [`Self::restore_path_state`]. `None` for any other object.
    pub fn path_state(&self, id: Id) -> Option<PathState> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.path_state(output);
        }
        match self.defs.get(id.0)? {
            Def::Path(d) if d.has_state() => self.path_slot(id.0).map(|slot| self.paths[slot].1),
            _ => None,
        }
    }

    fn reproject_locus_driver(&mut self, path: Id, driver: Id, owner: Id) {
        // shortcut: a point stays where the view that traced its curve anew
        // left it, until that view computes it too
        let near = self.is_near_parameter(driver);
        if let Some(previous) = self.path_state(driver).filter(|_| near) {
            let state = self.project_locus_driver(path, previous);
            self.install_locus_driver(driver, owner, state);
        }
    }

    fn put_path_state(&mut self, id: Id, slot: usize, state: PathState) {
        self.paths[slot].1 = state;
        self.values[id.0] = self.store_point_coordinates(id.0, PathDef::value(&state));
    }

    fn install_locus_driver(&mut self, driver: Id, owner: Id, state: PathState) {
        let Some(slot) = self.path_slot(driver.0) else {
            return;
        };
        let previous = self.paths[slot].1;
        if state != previous {
            let len = self.len().max(owner.0 + 1);
            let paths = &mut self.list_paths;
            if state.coords() != previous.coords() {
                paths.place_driver(driver, owner);
            }
            if paths.seen.len() < len {
                paths.seen.resize(len, paths.placements.len());
            }
            paths.placements.push((owner, driver, previous));
            self.put_path_state(driver, slot, state);
            self.refresh_driver_members(driver);
        }
    }

    pub(crate) fn add_saved_homogeneous_point(
        &mut self,
        label: &str,
        [x, y, z]: [f64; 3],
    ) -> Result<Id, Error> {
        if ![x, y, z].into_iter().all(f64::is_finite) {
            return Err(Error::NotFinite);
        }
        let value = Value::homogeneous_point(x, y, z);
        let (x, y) = match value.cartesian() {
            Value::Point { x, y } => (x, y),
            // Keep the XML triple even when it has no finite Cartesian
            // representation. The free definition still needs a finite seed.
            _ => (0.0, 0.0),
        };
        let id = self.add(label, Def::FreePoint { x, y })?;
        self.values[id.0] = self.store_point_coordinates(id.0, value);
        Ok(id)
    }

    pub(crate) fn add_saved_path_point(
        &mut self,
        label: &str,
        path: Id,
        x: f64,
        y: f64,
        bounds: Option<[f64; 2]>,
    ) -> Result<Id, Error> {
        if bounds.is_some_and(|[min, max]| min >= max || self.kind(path) != Kind::Function) {
            return Err(Error::NotFinite);
        }
        let state = if y.is_nan() {
            if !self.conditional_graph(path)
                || !x.is_finite()
                || self.function_value(path, x).is_some_and(|n| !n.is_nan())
            {
                return Err(Error::NotFinite);
            }
            PathState::undefined_graph(x, bounds)
        } else {
            PathState::saved(self, path, x, y, bounds)
        };
        self.add_with_path_state(label, Def::Path(PathDef::On { path }), Some(state), None)
    }

    pub(crate) fn add_saved_region_point(
        &mut self,
        label: &str,
        region: Id,
        state: PathState,
    ) -> Result<Id, Error> {
        let def = Def::Path(PathDef::InRegion { region });
        self.add_with_path_state(label, def, Some(state), None)
    }

    pub(crate) fn add_saved_curve_point(
        &mut self,
        label: &str,
        path: Id,
        t: f64,
    ) -> Result<Id, Error> {
        if self.kind(path) != Kind::Curve || !t.is_finite() {
            return Err(Error::NotFinite);
        }
        let state = PathState::saved_curve(self, path, t);
        self.add_with_path_state(label, Def::Path(PathDef::On { path }), Some(state), None)
    }

    /// Gives the point on a path `id` the state `state` read from another
    /// construction with [`Self::path_state`], and recomputes everything
    /// that depends on it. Returns how many dependent objects were
    /// recomputed. The point's value follows from the state as it is, and
    /// the next change of its path moves it from there.
    pub fn restore_path_state(&mut self, id: Id, state: PathState) -> Result<usize, Error> {
        let def = *self.defs.get(id.0).ok_or(Error::UnknownObject)?;
        let slot = match def {
            Def::Path(d) if d.has_state() => self.path_slot(id.0),
            _ => None,
        }
        .ok_or_else(|| Error::NotFree(self.labels[id.0].clone()))?;
        if !state.is_valid() {
            return Err(Error::NotFinite);
        }
        if state.same(&self.paths[slot].1) {
            return Ok(0);
        }
        if let Def::Path(PathDef::On { path }) = def {
            self.remember_path_animation_value(id, path, &state);
        }
        self.paths[slot].1 = state;
        self.values[id.0] = self.store_point_coordinates(id.0, PathDef::value(&state));
        Ok(self.propagate(id))
    }

    /// The state the point on a path `id` gets when its path is followed
    /// from the state `from` (`AlgoPointOnPath.compute`), without changing
    /// the construction: what an update of the point computes when its
    /// state before was `from`. For checks of the update order; `None` for
    /// any other object.
    pub fn follow_path_from(&self, id: Id, from: PathState) -> Option<PathState> {
        match *self.defs.get(id.0)? {
            Def::Path(d) if d.has_state() => Some(d.update(self, &from)),
            _ => None,
        }
    }

    /// Whether [`Self::move_point`] accepts `id`: a free point, a free
    /// vector, or a point made by `Point(path)`, which moves along its path.
    pub fn is_movable(&self, id: Id) -> bool {
        if let Some((local, output)) = self.tool_source(id) {
            return local.path_state(output).is_some() && local.is_movable(output);
        }
        matches!(
            self.defs.get(id.0),
            Some(
                Def::FreePoint { .. }
                    | Def::Vector(VectorDef::Free { .. })
                    | Def::Path(
                        PathDef::On { .. }
                            | PathDef::InRegion { .. }
                            | PathDef::RigidEndpoint { .. }
                            | PathDef::RigidCopyEndpoint { .. }
                            | PathDef::FixedEndpoint { .. }
                    )
            )
        )
    }

    /// Where the record of object `i` is kept in `conics`.
    fn conic_slot(&self, i: usize) -> Option<usize> {
        self.conics
            .binary_search_by_key(&i, |&(owner, _)| owner)
            .ok()
    }

    /// The conic state of `id`, as GeoGebra's `GeoConicND` would hold it:
    /// the record of a general conic or of a transformed circle, and for
    /// any other defined circle the record GeoGebra's circle commands make.
    /// `None` for other objects and for an undefined circle that keeps no
    /// record. A record may be undefined ([`ConicData::defined`]).
    pub fn conic(&self, id: Id) -> Option<ConicData> {
        if let Some(&(_, record)) = self.walk_conics.iter().find(|&&(var, _)| var == id) {
            return Some(record);
        }
        let kind = self.defs.get(id.0)?.kind();
        let id = self.conditional_source(id)?;
        if let Some((local, output)) = self.tool_source(id) {
            return local.conic(output);
        }
        if matches!(kind, Kind::Circle | Kind::Conic) && self.kind(id) == Kind::Line {
            return self.conic_from_line(id);
        }
        if let Some(conic) = self.copied_conic(id) {
            return Some(conic);
        }
        match self.defs.get(id.0)? {
            Def::ImplicitCurve(index)
                if self.kind(id) == Kind::Conic && self.value(id).is_defined() =>
            {
                self.implicit_curves[*index as usize].1.conic
            }
            Def::GeneralConic(_) | Def::Equation(_) => {
                self.conic_slot(id.0).map(|slot| self.conics[slot].1)
            }
            Def::Expr(_) if self.kind(id) == Kind::Conic => expr::copied_conic(self, id),
            _ => match self.values[id.0] {
                Value::Circle { cx, cy, r } => Some(ConicData::circle(cx, cy, r)),
                _ => None,
            },
        }
    }

    fn conic_from_line(&self, id: Id) -> Option<ConicData> {
        let (a, b, c) = self.raw_carrier(id)?;
        let mut conic = ConicData::new();
        // GeoConicND.set(GeoLine) classifies the linear equation as a double line.
        conic.set_matrix([0.0, 0.0, c, 0.0, a / 2.0, b / 2.0]);
        Some(conic)
    }

    /// The stored fields a reader sees when it does not check definedness.
    /// General conics already carry these fields in their current record.
    pub(crate) fn conic_fields(&self, id: Id) -> Option<ConicData> {
        self.conic(id).or_else(|| {
            let mut data = self.circle_record(id)?;
            // A NaN radius writes a defined empty quadric. A negative
            // radius leaves earlier geometry in an undefined record.
            data.defined = data.half_axes[0].is_nan();
            Some(data)
        })
    }

    /// The active source of a conditional object. Branches precede their
    /// result in the construction.
    pub(crate) fn conditional_source(&self, id: Id) -> Option<Id> {
        self.conditional_source_with_vertex_work(id, &mut None)
            .flatten()
    }

    pub(crate) fn conditional_source_with_vertex_work(
        &self,
        mut id: Id,
        work: &mut Option<&mut usize>,
    ) -> Option<Option<Id>> {
        let end = expr::carrier_deadline();
        loop {
            let Some(Def::Conditional { args, .. }) = self.defs.get(id.0) else {
                // a copy of a list element stands for the object it shows
                match self.defs.get(id.0) {
                    Some(Def::Expr(_)) => match expr::copied_object(self, id) {
                        Some(source) if source.0 < id.0 && expr::charge_carrier(end) => {
                            id = source;
                            continue;
                        }
                        _ => return Some(Some(id)),
                    },
                    _ => return Some(Some(id)),
                }
            };
            if !self.values[id.0].is_defined() {
                return Some(None);
            }
            let args = self.list(*args);
            if let Some(left) = work {
                **left = left.checked_sub(args.len())?;
            }
            let Some(branch) = expr::conditional_branch(self, args, end) else {
                return Some(None);
            };
            if branch.0 >= id.0 {
                return Some(None);
            }
            id = branch;
        }
    }

    /// The current contents of a text object.
    pub fn is_independent_text(&self, id: Id) -> bool {
        self.defs
            .get(id.0)
            .is_some_and(|def| def.kind() == Kind::Text)
            && expr::is_independent_text(self, id)
    }

    /// A list literal with no construction dependencies.
    pub fn is_independent_list(&self, id: Id) -> bool {
        self.exists(id) && self.kind(id) == Kind::List && expr::independent_list(self, id)
    }

    /// Original source retained for definitions that need it for display.
    pub fn construction_source(&self, id: Id) -> Option<&str> {
        self.construction_sources
            .get(&id)
            .filter(|source| !source.starts_with(COMMAND_SOURCE))
            .map(String::as_str)
    }

    /// The command call that made an object whose definition the kernel
    /// does not keep in a form it can print (`First(L, 2)`): the definition
    /// string of `AlgoElement.getDefinition`.
    pub fn command_source(&self, id: Id) -> Option<&str> {
        self.construction_sources
            .get(&id)
            .and_then(|source| source.strip_prefix(COMMAND_SOURCE))
    }

    pub(crate) fn remember_command_source(&mut self, id: Id, call: &str) {
        if !self.construction_sources.contains_key(&id) {
            self.remember_construction_source(id, &format!("{COMMAND_SOURCE}{call}"));
        }
    }

    /// The accepted definition of a file object whose portable syntax cannot
    /// always be recovered from its compact kernel definition.
    pub fn file_definition(&self, id: Id) -> Option<&str> {
        self.file_definitions.get(&id).map(Box::as_ref)
    }

    /// Retains the definition at creation or replacement, independently of
    /// any undo history. An editor can still supply a definition at save time
    /// if an unusually large construction exhausts the retention budget.
    pub fn retain_file_definition(&mut self, id: Id, source: &str) {
        self.remove_file_definition(id);
        if id.0 < self.defs.len()
            && !source.is_empty()
            && source.len() <= self.available_definition_source_bytes()
        {
            self.definition_source_bytes += source.len();
            self.file_definitions.insert(id, source.into());
        }
    }

    fn remove_file_definition(&mut self, id: Id) {
        if let Some(source) = self.file_definitions.remove(&id) {
            self.definition_source_bytes -= source.len();
        }
    }

    /// The definitions and colour channels that the readers of `id` keep as
    /// texts call it `to` instead of `names` from now on.
    pub(crate) fn rename_in_sources(&mut self, id: Id, names: &[&str], to: &str) {
        use crate::{bound, spreadsheet};

        let name: &bound::NewName = &|name| names.contains(&name).then_some(to);
        self.rename_in_channels(names, to);
        let mut pending = vec![id];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(parent) = pending.pop() {
            let readers: Vec<Id> = self.children(parent).collect();
            for id in readers.into_iter().filter(|&id| seen.insert(id)) {
                if self.label(id).starts_with('\0') {
                    pending.push(id);
                }
                if let Some(source) = self.file_definition(id) {
                    let source = bound::rename_line(source, name, false);
                    self.retain_file_definition(id, &source);
                }
                if let Some(source) = self.construction_sources.get(&id) {
                    let source = bound::rename_words(source, name);
                    self.remember_construction_source(id, &source);
                }
                if let Some(input) = self.cell_inputs.get_mut(&id) {
                    *input = spreadsheet::renamed_input(input, name, false);
                }
            }
        }
    }

    fn available_definition_source_bytes(&self) -> usize {
        const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;
        MAX_RETAINED_BYTES - self.definition_source_bytes - self.reserved_definition_source_bytes
    }

    pub(crate) fn reserve_definition_sources(&mut self, bytes: usize) -> Result<(), String> {
        if bytes > self.available_definition_source_bytes() {
            return Err("construction definition source budget exhausted".into());
        }
        self.reserved_definition_source_bytes += bytes;
        Ok(())
    }

    pub(crate) fn release_definition_sources(&mut self, bytes: usize) {
        self.reserved_definition_source_bytes -= bytes;
    }

    fn remove_construction_source(&mut self, id: Id) -> Option<String> {
        let source = self.construction_sources.remove(&id)?;
        self.definition_source_bytes -= source.len();
        Some(source)
    }

    pub(crate) fn remember_construction_source(&mut self, id: Id, source: &str) {
        self.remove_construction_source(id);
        if !source.is_empty() && source.len() <= self.available_definition_source_bytes() {
            self.definition_source_bytes += source.len();
            self.construction_sources.insert(id, source.to_owned());
        }
    }

    /// The displayed value of a symbolic computation.
    pub fn symbolic_value(&self, id: Id) -> Option<String> {
        let value = expr::symbolic_value(self, id)?;
        // the CAS names the variable of every function `x`
        Some(match self.function_variable(id) {
            Some(name) if self.kind(id) == Kind::Function && name != "x" => {
                expr::rename_x(&value, name)
            }
            _ => value,
        })
    }

    pub fn text(&self, id: Id) -> Option<&str> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.text(output);
        }
        expr::text_value(self, id)
    }

    /// The value of a point or a vector that prints in a coordinate style
    /// other than the Cartesian one: `1 + 2ί` or `(2.24; 63.43°)`. `None`
    /// for any other object and for the Cartesian style.
    pub fn coordinate_value(&self, id: Id) -> Option<String> {
        expr::coordinate_value(self, id)
    }

    /// Compares two objects for the Relation tool without adding an object.
    pub fn compare_objects(&self, a: Id, b: Id) -> Option<Vec<algo::predicate::RelationReport>> {
        if [a, b].iter().any(|id| id.index() >= self.len()) {
            return None;
        }
        expr::compare_objects(self, &[a, b])
    }

    /// The relation report of two to four objects (`app.showRelation` with
    /// the points a selection rectangle of the relation tool encloses).
    pub fn compare_many(&self, objects: &[Id]) -> Option<Vec<algo::predicate::RelationReport>> {
        if !(2..=4).contains(&objects.len()) || objects.iter().any(|id| id.index() >= self.len()) {
            return None;
        }
        expr::compare_objects(self, objects)
    }

    /// Evaluate a Relation input with temporary operands, leaving the
    /// construction unchanged. Existing labels allow the dialog to prove
    /// its numerical findings.
    pub fn evaluate_relation(
        &mut self,
        args: &[&str],
    ) -> Result<(Vec<algo::predicate::RelationReport>, Vec<String>), String> {
        expr::evaluate_relation(self, args)
    }

    /// The current numerical findings of a Relation command.
    pub fn relation_reports(&self, id: Id) -> Option<Vec<algo::predicate::RelationReport>> {
        expr::relation_reports(self, id)
    }

    /// Whether an intersection algorithm of the reference made the point
    /// (`AlgoIntersectAbstract`, which can draw trimmed lines). The crossing
    /// of a path with the edges of a polygon or a broken line is not one.
    pub fn is_intersection(&self, id: Id) -> bool {
        match self.def(id) {
            Def::IntersectLines(..)
            | Def::IntersectLineCircle { .. }
            | Def::IntersectCircles { .. }
            | Def::IntersectConics(_)
            | Def::IntersectLineConic(_) => true,
            Def::IntersectBoundary(def) => !def.crosses_edges(),
            _ => false,
        }
    }

    /// Whether `id` is a function of one variable but y with true or false
    /// values, an inequality the reference can draw on the x-axis.
    pub fn is_line_inequality(&self, id: Id) -> bool {
        self.kind(id) == Kind::Function && expr::inequality::is_line_inequality(self, id)
    }

    /// A numeric function of exactly two arguments (`GeoFunctionNVar.isFun2Var`).
    pub fn is_numeric_two_variable_function(&self, id: Id) -> bool {
        self.kind(id) == Kind::FunctionNVar
            && matches!(
                expr::inequality::two_variable_result(self, id),
                Some(expr::Ty::Num(_))
            )
    }

    /// Whether a function of two coordinates defines a filled plane region.
    pub fn is_plane_inequality(&self, id: Id) -> bool {
        expr::inequality::is_inequality(self, id)
    }

    /// Whether the graphics view shows the region of a Boolean function of
    /// two variables (`GeoFunctionNVar.showInEuclidianView`): one that
    /// [`Construction::is_plane_inequality`] holds for may be never drawn.
    pub fn draws_inequality(&self, id: Id) -> bool {
        self.is_plane_inequality(id) && expr::inequality::is_shown(self, id)
    }

    /// Whether the plane inequality `id` reads one coordinate alone: the
    /// reference makes a function of one variable of it, which is a path.
    pub fn reads_one_coordinate(&self, id: Id) -> bool {
        expr::inequality::reads_one_coordinate(self, id)
    }

    /// Whether `id` is a Boolean function of one variable
    /// (`GeoFunction.isBooleanFunction`), which has no graph.
    pub fn is_boolean_function(&self, id: Id) -> bool {
        expr::inequality::boolean_function(self, id).is_some()
    }

    /// `Some(of_y)` for a Boolean function of one variable whose region the
    /// graphics view draws (`GeoFunction.showInEuclidianView` with its
    /// inequalities valid), `true` when the variable is `y`.
    pub fn line_inequality(&self, id: Id) -> Option<bool> {
        let of_y = expr::inequality::line_inequality(self, id)?;
        self.inequality_borders(id).map(|_| of_y)
    }

    /// Whether the region of the inequality `id`, of one or two
    /// coordinates, holds the point (`DrawInequality.hit2`).
    pub fn inequality_contains(&self, id: Id, x: f64, y: f64) -> bool {
        match self.line_inequality(id) {
            Some(of_y) => self.function_value(id, if of_y { y } else { x }) == Some(1.0),
            None => self.is_plane_inequality(id) && self.function_value_xy(id, x, y) == Some(1.0),
        }
    }

    /// Desktop's evaluate(x, y) leaves any remaining parameters at the
    /// values set by the most recent full call. The xy plane instead
    /// supplies zero for every further coordinate.
    pub fn function_slice_value_xy(&self, id: Id, x: f64, y: f64) -> Option<f64> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.function_slice_value_xy(output, x, y);
        }
        if !matches!(self.value(id), Value::FunctionNVar) {
            return None;
        }
        if expr::system_arity(self, id) <= 2 {
            return self.function_value_xy(id, x, y);
        }
        let work = expr::IntersectionWork::new();
        let mut state = [0.; 16];
        state[0] = y;
        if let Some(tail) = expr::last_function_arguments(self, id, &work) {
            state[1..=tail.len()].copy_from_slice(tail);
        }
        let value = work.sample_system(self, id, x, &state);
        (!work.exhausted()).then_some(value)
    }

    /// Evaluates a multivariate function on the xy plane, with zeros
    /// supplied for every coordinate beyond the first two.
    pub fn function_value_xy(&self, id: Id, x: f64, y: f64) -> Option<f64> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.function_value_xy(output, x, y);
        }
        if !matches!(self.value(id), Value::FunctionNVar) {
            return None;
        }
        Some(expr::IntersectionWork::new().sample_system(self, id, x, &[y]))
    }

    /// The coefficient entries of the equation object `id` (see
    /// [`Def::Equation`]), `None` for any other object. The entries are
    /// indices into the construction's expression table; a number of
    /// `Vec<u32>` length 3 makes a line and length 6 a conic.
    pub fn equation_coefficients(&self, id: Id) -> Option<Vec<u32>> {
        match self.defs.get(id.0)? {
            Def::Equation(d) => self
                .equations
                .get(d.index as usize)
                .map(|(_, r)| r.coeffs.clone()),
            _ => None,
        }
    }

    /// `GeoElement.isIndependent`: made of constants, by no command.
    pub fn is_independent(&self, id: Id) -> bool {
        expr::independent_definition(self, self.def(id)) || self.is_independent_list(id)
    }

    /// Whether a line or conic equation has no construction dependencies.
    pub fn is_independent_equation(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Equation(d) if expr::equation::parents(self, d).is_empty())
    }

    pub(crate) fn check(&self, def: &Def) -> Result<(), Error> {
        match *def {
            Def::XAxis
            | Def::YAxis
            | Def::Boolean(_)
            | Def::Button
            | Def::InputBox(None)
            | Def::PenStroke
            | Def::ToolOutput { .. }
            | Def::Turtle => Ok(()),
            Def::Chart(d) => d.check(self),
            Def::Walk(d) => d.check(self),
            Def::Prove(d) => d.check(self),
            Def::Image(list) => self.expect_list(list, POINT),
            Def::Conditional { args, kind } => {
                let ids = self.list(args);
                let expected = expr::conditional_kind(kind).ok_or(Error::UnknownObject)?;
                if ids.len() < 2 {
                    return Err(Error::UnknownObject);
                }
                let (pairs, fallback) = ids.as_chunks::<2>();
                for &[condition, branch] in pairs {
                    self.expect(condition, &[Kind::Boolean])?;
                    self.expect(branch, expected)?;
                }
                for &branch in fallback {
                    self.expect(branch, expected)?;
                }
                Ok(())
            }
            Def::InputBox(Some(linked)) => {
                if self.defs.get(linked.0).is_some() || axis::get(linked).is_some() {
                    Ok(())
                } else {
                    Err(Error::UnknownObject)
                }
            }
            Def::FreePoint { x, y } => {
                if x.is_finite() && y.is_finite() {
                    Ok(())
                } else {
                    Err(Error::NotFinite)
                }
            }
            Def::Number(v) | Def::Angle(v) => {
                if v.is_finite() {
                    Ok(())
                } else {
                    Err(Error::NotFinite)
                }
            }
            Def::Line(p, q) | Def::Segment(p, q) | Def::Midpoint(p, q) | Def::Distance(p, q) => {
                self.expect(p, POINT)?;
                self.expect(q, POINT)
            }
            Def::Perpendicular { through, to } | Def::Parallel { through, to } => {
                // A function is a direction too (`Lineable2D`).
                self.expect(through, POINT)?;
                self.expect(to, &[Kind::Line, Kind::Segment, Kind::Function])
            }
            Def::CircleThrough { center, through } => {
                self.expect(center, POINT)?;
                self.expect(through, POINT)
            }
            Def::CircleRadius { center, radius } => {
                self.expect(center, POINT)?;
                self.expect(radius, NUMBER)
            }
            Def::IntersectLines(l, m) => {
                self.expect(l, LINE)?;
                self.expect(m, LINE)
            }
            Def::IntersectLineCircle {
                line,
                circle,
                which,
            } => {
                self.expect(line, LINE)?;
                self.expect(circle, CIRCLE)?;
                check_index(which)
            }
            Def::IntersectCircles { c1, c2, which, .. } => {
                self.expect(c1, CIRCLE)?;
                self.expect(c2, CIRCLE)?;
                check_index(which)
            }
            Def::IntersectConics(d) => d.check(self),
            Def::IntersectLineConic(d) => d.check(self),
            Def::IntersectBoundary(d) => d.check(self),
            Def::Lines(d) => d.check(self),
            Def::Conic(d) => d.check(self),
            Def::Measure(d) => d.check(self),
            Def::AngleObject(d) => d.check(self),
            Def::Transform(d) => d.check(self),
            Def::Vector(d) => d.check(self),
            Def::Predicate(d) => d.check(self),
            Def::Point(d) => d.check(self),
            // the tree was checked when it was parsed or handed in
            Def::Expr(d) => expr::check_handle(self, d),
            Def::Polygon(d) => d.check(self),
            Def::GeneralConic(d) => d.check(self),
            Def::ConicPart(d) => d.check(self),
            Def::Path(d) => d.check(self),
            Def::Arc(d) => d.check(self),
            // the coefficient entries were checked when they were parsed
            Def::Equation(d) => crate::expr::equation::check(self, d),
            Def::ImplicitCurve(index) => self
                .implicit_curves
                .get(index as usize)
                .filter(|(owner, _)| *owner == self.len())
                .map(|_| ())
                .ok_or(Error::UnknownObject),
            Def::Locus(d) => d.check(self),
            Def::Optimize(d) => d.check(self),
            Def::Calculus(d) => d.check(self),
            Def::Discrete(d) => d.check(self),
            Def::Analysis(d) => d.check(self),
        }
    }

    pub(crate) fn expect(&self, id: Id, expected: &'static [Kind]) -> Result<(), Error> {
        if !self.exists(id) {
            return Err(Error::UnknownObject);
        }
        let found = self.kind(id);
        if expected.contains(&found) || (found == Kind::Angle && expected.contains(&Kind::Number)) {
            Ok(())
        } else {
            Err(Error::WrongKind {
                label: self.label(id).to_string(),
                expected,
                found,
            })
        }
    }

    pub(crate) fn closest_path_parameter(&self, id: Id) -> f64 {
        self.closest_path_parameters
            .get(&id.0)
            .copied()
            .unwrap_or(0.0)
    }

    fn curve_projection_seed(&self, id: Id, saved: (f64, f64)) -> Option<f64> {
        let Def::Point(PointDef::Closest { path, point }) = self.def(id) else {
            return None;
        };
        if self.kind(path) != Kind::Curve {
            return None;
        }
        let g = algo::path::geom(self, path);
        if !g.is_defined() {
            return None;
        }
        let fresh = algo::path::project_on(&g, self.point(point)?, 0.);
        let mut state = fresh;
        state.set_coords_hom(&g, saved.0, saved.1, 1.);
        state.parameter().is_finite().then_some(state.parameter())
    }

    /// While checking a file, PathParameter and later expressions must
    /// see the saved point. Only after those checks do we project again.
    pub(crate) fn read_curve_projection(&mut self, id: Id, x: f64, y: f64) -> Result<(), Error> {
        let invalid = || Error::NotFree(self.label(id).to_owned());
        let Def::Point(PointDef::Closest { path, point }) = self.def(id) else {
            return Err(invalid());
        };
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::NotFinite);
        }
        if self.kind(path) != Kind::Curve {
            return Err(invalid());
        }
        let current = self.point(id).ok_or_else(invalid)?;
        if current == (x, y) {
            return Ok(());
        }
        let source = self.point(point).ok_or_else(invalid)?;
        let same = |a: f64, b: f64| {
            a.is_finite()
                && b.is_finite()
                && (a - b).abs() <= 1e-9 * 1.0_f64.max(a.abs()).max(b.abs())
        };
        let same_distance = same(
            (x - source.0).hypot(y - source.1),
            (current.0 - source.0).hypot(current.1 - source.1),
        );
        let (t, foot) = self
            .saved_curve_parameter(path, source, (x, y), same_distance)
            .ok_or_else(invalid)?;
        if !same(foot.0, x) || !same(foot.1, y) {
            return Err(invalid());
        }
        self.closest_path_parameters.insert(id.0, t);
        self.values[id.0] = Value::Point { x, y };
        self.propagate(id);
        Ok(())
    }

    /// Recover the retained circle parameter from the saved projection when
    /// the current input cannot supply an angle.
    pub fn saved_closest_circle_angle(&self, id: Id, x: f64, y: f64) -> Option<f64> {
        let Def::Point(PointDef::Closest { path, point }) = self.def(id) else {
            return None;
        };
        let (_, parameter) = algo::point::closest_circle(self, path, point, 0.0)?;
        if parameter.is_some() {
            return None;
        }
        algo::point::circle_angle_from_position(self, path, (x, y))
    }

    pub(crate) fn restore_closest_circle_angle(&mut self, id: Id, angle: f64) -> Result<(), Error> {
        let Def::Point(PointDef::Closest { path, point }) = self.def(id) else {
            return Err(Error::NotFree(self.label(id).to_owned()));
        };
        if !angle.is_finite() {
            return Err(Error::NotFinite);
        }
        let Some((value, None)) = algo::point::closest_circle(self, path, point, angle) else {
            return Ok(());
        };
        if !value.is_valid() {
            return Err(Error::NotFinite);
        }
        self.closest_path_parameters.insert(id.0, angle);
        if !self.values[id.0].identical(&value) {
            self.values[id.0] = value;
            self.propagate(id);
        }
        Ok(())
    }

    fn closest_point(&mut self, i: usize, path: Id, point: Id, track_replay: bool) -> Value {
        let previous = self.closest_path_parameter(Id(i));
        if self.kind(path) == Kind::Curve {
            let Some(p) = self.point(point) else {
                return Value::Undefined;
            };
            let g = algo::path::geom(self, path);
            if !g.is_defined() {
                return Value::Undefined;
            }
            let state = algo::path::project_on(&g, p, previous);
            self.closest_path_parameters.insert(i, state.parameter());
            if track_replay && state.parameter().to_bits() != previous.to_bits() {
                self.last_update_requires_replay = true;
            }
            return state.value().unwrap_or(Value::Undefined);
        }
        let Some(circle) = algo::point::circle_geometry(self, path) else {
            if matches!(
                self.value(path),
                Value::Conic { ty } if !matches!(ty, ConicType::SinglePoint | ConicType::Empty)
            ) && self.closest_path_parameters.remove(&i).is_some()
                && track_replay
            {
                self.last_update_requires_replay = true;
            }
            return self.compute(Def::Point(PointDef::Closest { path, point }), i);
        };
        let Some((value, parameter)) =
            algo::point::closest_circle_with_geometry(self, circle, point, previous)
        else {
            return Value::Undefined;
        };
        if !value.is_valid() {
            return Value::Undefined;
        }
        if let Some(parameter) = parameter {
            if track_replay {
                self.changed_closest_angle |= previous.to_bits() != parameter.to_bits();
                self.replaced_closest_angles.push(Id(i));
            }
            self.closest_path_parameters.insert(i, parameter);
        } else if track_replay && circle.half_axes[0] >= crate::tol::STANDARD_PRECISION {
            self.used_retained_closest_angle = true;
        }
        value
    }

    /// `def` is the definition of the object at index `i`.
    fn compute(&self, def: Def, i: usize) -> Value {
        if let Def::AngleObject(AngleDef {
            source: AngleSource::Free(raw),
            style,
        }) = def
        {
            let value = self.clamp_slider(Id(i), style.value(raw));
            return if value.is_nan() {
                Value::Undefined
            } else {
                Value::Number(value)
            };
        }
        if let Def::Point(PointDef::Coordinates { list, slot }) = def {
            return self.compute_point_row(list, slot, self.output_owner(Id(i)));
        }
        if let Def::Analysis(AnalysisDef::Spline(input)) = def {
            return self
                .analysis
                .spline_object(self, i, input)
                .unwrap_or(Value::Undefined);
        }
        if let Def::PenStroke = def {
            return self
                .strokes
                .get(&Id(i))
                .map_or(Value::Undefined, algo::stroke::StrokeData::value);
        }
        if let Def::Turtle = def {
            return self.turtle_value(Id(i));
        }
        if let Def::Point(PointDef::Random(r)) = def {
            return self.random_point(Id(i), r).unwrap_or(Value::Undefined);
        }
        if let Def::Polygon(PolygonDef::RegularVertex { a, b, n, k }) = def {
            return algo::polygon::regular_vertex(self, a, b, n, k, self.values.get(i).copied())
                .unwrap_or(Value::Undefined);
        }
        self.compute_with(def, |c| c.hints[i])
    }

    fn compute_point_row(&self, list: Id, slot: u32, owner: Option<Id>) -> Value {
        // The journal keeps the original slot numbers. The former first
        // point no longer takes a coordinate row after its label is freed.
        let slot = if owner.is_some_and(|id| self.former_owner_label(id).is_some()) {
            slot.saturating_sub(1)
        } else {
            slot
        };
        PointDef::Coordinates { list, slot }
            .compute(self)
            .filter(Value::is_valid)
            .unwrap_or(Value::Undefined)
    }

    /// Computes `def` with the hint that `hint` gives, which is only asked
    /// for by intersections.
    fn compute_with(&self, def: Def, hint: impl Fn(&Self) -> algo::intersect::Hint) -> Value {
        match self.try_compute(def, hint) {
            Some(v) if v.is_valid() => v,
            // The fit algorithm checks GeoLine.isDefined itself. Its finite inputs
            // can produce an infinite coefficient and a usable direction.
            Some(v @ Value::Line { .. }) if matches!(def, Def::Lines(LineDef::Fit { .. })) => v,
            // `GeoVec3D.lineThroughPointVector` keeps the line of a vector with
            // an infinite coordinate defined (`GeoLine.isDefined` refuses NaN).
            Some(v @ Value::Line { .. })
                if matches!(
                    def,
                    Def::Vector(VectorDef::LineVector(..) | VectorDef::OrthoLineVector(..))
                        // `lineThroughPoints` of a point with an infinite coordinate
                        | Def::Line(..)
                ) =>
            {
                v
            }
            _ => Value::Undefined,
        }
    }

    /// [`Self::try_compute`] for a command inside an expression. Out of
    /// line, so that `try_compute` stays inlined in the update loop.
    /// `hint` is the intersection hint taken when the expression was
    /// parsed; it stands for the entry in `hints` that an object has.
    #[inline(never)]
    pub(crate) fn command_value(&self, def: Def, hint: algo::intersect::Hint) -> Option<Value> {
        let hint = if matches!(def, Def::IntersectLineCircle { .. }) {
            algo::intersect::Hint::Lookup
        } else {
            hint
        };
        self.try_compute(def, |_| hint).map(Value::cartesian)
    }

    /// `None` means the object is undefined for the current inputs.
    #[inline(always)]
    fn try_compute(
        &self,
        def: Def,
        hint: impl Fn(&Self) -> algo::intersect::Hint,
    ) -> Option<Value> {
        match def {
            Def::XAxis | Def::YAxis => axis::definition(def).map(|axis| axis.value),
            Def::FreePoint { x, y } => Some(Value::Point { x, y }),
            Def::Number(v) | Def::Angle(v) => Some(Value::Number(v)),
            Def::Boolean(v) => Some(Value::Bool(v)),
            Def::Conditional { args, kind } => {
                let branch =
                    expr::conditional_branch(self, self.list(args), expr::carrier_deadline())?;
                match (kind, self.stored_value(branch)) {
                    // `GeoLine.set` copies the coefficients of a segment.
                    (Kind::Line, Value::Segment { .. }) => {
                        let (x, y, z) = self.raw_carrier(branch)?;
                        algo::line_value(x, y, z)
                    }
                    (Kind::Conic, Value::Circle { .. }) => {
                        let conic = self.conic(branch)?;
                        Some(algo::general_conic::value(Kind::Conic, &conic))
                    }
                    (Kind::Circle | Kind::Conic, Value::Line { .. }) => {
                        let conic = self.conic_from_line(branch)?;
                        Some(algo::general_conic::value(Kind::Conic, &conic))
                    }
                    (Kind::Line, Value::Conic { .. } | Value::Circle { .. }) => None,
                    (_, value) => Some(value),
                }
            }
            Def::Button => Some(Value::Button),
            Def::InputBox(_) => Some(Value::InputBox),
            Def::Chart(d) => Some(d.compute(self, None).value),
            // the elements are kept by the construction (see `compute`)
            Def::Walk(_) => None,
            Def::ToolOutput {
                invocation, output, ..
            } => self.tool_output_value(invocation, output),
            // the stroke keeps its value in its record (see `compute`)
            Def::PenStroke => None,
            // and so does a turtle
            Def::Turtle => None,
            Def::Image(list) => self
                .list(list)
                .iter()
                .all(|&id| self.stored_value(id).is_defined())
                .then_some(Value::Image),
            Def::Line(p, q) => algo::basic::line(self, p, q),
            Def::Segment(p, q) => algo::basic::segment(self, p, q),
            Def::Midpoint(p, q) => algo::basic::midpoint(self, p, q),
            Def::Distance(p, q) => algo::basic::distance(self, p, q),
            Def::Perpendicular { through, to } => algo::basic::perpendicular(self, through, to),
            Def::Parallel { through, to } => algo::basic::parallel(self, through, to),
            Def::CircleThrough { center, through } => algo::circle::through(self, center, through),
            Def::CircleRadius { center, radius } => algo::circle::with_radius(self, center, radius),
            Def::IntersectLines(l, m) => algo::intersect::lines(self, l, m),
            Def::IntersectLineCircle {
                line,
                circle,
                which,
            } => {
                let swapped = self.intersection_swaps.contains(&(line, circle));
                algo::intersect::line_circle(
                    self,
                    line,
                    circle,
                    which ^ u8::from(swapped),
                    hint(self),
                )
            }
            Def::IntersectCircles {
                c1,
                c2,
                which,
                special,
            } => {
                let swapped = self.intersection_swaps.contains(&(c1, c2));
                algo::intersect::circles(
                    self,
                    c1,
                    c2,
                    which ^ u8::from(swapped),
                    special == Some(true),
                    hint(self),
                )
            }
            Def::IntersectConics(d) => d.compute(self),
            Def::IntersectLineConic(d) => d.compute(self),
            Def::IntersectBoundary(d) => d.compute(self),
            Def::Lines(d) => d.compute(self),
            Def::Conic(d) => d.compute(self),
            Def::Measure(d) => d.compute(self),
            Def::AngleObject(d) => d.compute(self),
            Def::Transform(d) => d.compute(self),
            Def::Vector(d) => d.compute(self),
            Def::Predicate(d) => d.compute(self),
            Def::Prove(_) => None,
            Def::Point(d) => d.compute(self),
            Def::Expr(d) => Some(expr::current(self, d)),
            Def::Polygon(d) => d.compute(self),
            Def::GeneralConic(d) => d.compute(self),
            Def::ConicPart(d) => d.compute(self),
            Def::Path(d) => d.compute(self),
            Def::Arc(d) => d.compute(self),
            Def::Equation(d) => Some(expr::equation::current(self, d)),
            Def::ImplicitCurve(_) => None,
            Def::Locus(d) => d.compute(self),
            Def::Optimize(d) => d.compute(self),
            Def::Calculus(d) => d.compute(self),
            Def::Discrete(_) => None,
            Def::Analysis(d) => d.compute(self),
        }
    }

    /// The coordinates of the point `id`, when it has finite ones.
    pub fn point(&self, id: Id) -> Option<(f64, f64)> {
        self.cartesian_point(id)
            .filter(|(x, y)| x.is_finite() && y.is_finite())
    }

    /// A Cartesian point can have an infinite coordinate with weight 1.
    /// Projective points at infinity have no Cartesian coordinates.
    pub(crate) fn cartesian_point(&self, id: Id) -> Option<(f64, f64)> {
        match self.value(id) {
            Value::Point { x, y } => Some((x, y)),
            _ => None,
        }
    }

    /// A line with `(a, b)` of unit length (see [`Value::unit_line`]).
    #[allow(dead_code)] // part of the accessor set; every rule here reads lines raw
    pub(crate) fn line(&self, id: Id) -> Option<(f64, f64, f64)> {
        self.value(id).unit_line()
    }

    /// A line's raw coefficients, as GeoGebra holds them (see [`Value::Line`]).
    /// For code that follows an upstream formula on raw coefficients.
    pub(crate) fn raw_line(&self, id: Id) -> Option<(f64, f64, f64)> {
        match self.value(id) {
            Value::Line { a, b, c } => Some((a, b, c)),
            _ => None,
        }
    }

    /// The infinite line that a line or a segment lies on, with `(a, b)` of
    /// unit length. `None` for a segment whose end points coincide.
    #[allow(dead_code)] // part of the accessor set; every rule here reads carriers raw
    pub(crate) fn carrier(&self, id: Id) -> Option<(f64, f64, f64)> {
        match self.value(id) {
            Value::Segment { .. } if self.segment_carriers.contains_key(&id) => {
                let (a, b, c) = self.segment_carriers[&id];
                Value::Line { a, b, c }.unit_line()
            }
            Value::Segment { x1, y1, x2, y2 } => line_through((x1, y1), (x2, y2)),
            v => v.unit_line(),
        }
    }

    /// The raw coefficients of the line that a line, ray or segment lies on. For
    /// a segment they are those of `GeoVec3D.lineThroughPoints` from its start
    /// to its end point, which is what GeoGebra's `GeoSegment` holds; they are
    /// all zero when the end points coincide.
    pub(crate) fn raw_carrier(&self, id: Id) -> Option<(f64, f64, f64)> {
        match self.value_slot(id) {
            Value::Line { a, b, c } => Some((a, b, c)),
            Value::Ray { a, b, c, .. } if algo::line_is_defined([a, b, c]) => Some((a, b, c)),
            Value::Segment { .. } if self.segment_carriers.contains_key(&id) => {
                Some(self.segment_carriers[&id])
            }
            Value::Segment { x1, y1, x2, y2 } => Some(join((x1, y1), (x2, y2))),
            _ => None,
        }
    }

    /// The coefficients a conditional segment took from a selected line,
    /// when they are not those of its end points.
    pub(crate) fn segment_carrier(&self, id: Id) -> Option<(f64, f64, f64)> {
        match self.value(id) {
            Value::Segment { .. } => self.segment_carriers.get(&id).copied(),
            _ => None,
        }
    }

    fn set_segment_carrier(&mut self, id: Id, carrier: Option<(f64, f64, f64)>) {
        match carrier {
            Some(carrier) => self.segment_carriers.insert(id, carrier),
            None => self.segment_carriers.remove(&id),
        };
    }

    /// The state of a new conditional segment: `AlgoIf` starts from a copy
    /// of `GeoList.getGenericElement(alternatives)`, the last alternative of
    /// the leading run that a segment can be set from.
    fn conditional_segment_copy(&self, args: IdList) -> (Value, Option<(f64, f64, f64)>) {
        let ids = self.list(args);
        let mut generic = None;
        for (k, &id) in ids.iter().enumerate() {
            let alternative = k % 2 == 1 || k + 1 == ids.len();
            if !alternative {
                continue;
            }
            if self.kind(id) != Kind::Segment {
                break;
            }
            generic = Some(id);
        }
        let Some(id) = generic else {
            return (Value::Undefined, None);
        };
        (self.stored_value(id), self.segment_carrier(id))
    }

    /// `AlgoIf.compute` for a segment output, from the state the output
    /// holds. A selected segment brings the coefficients it carries. A false condition first applies the else
    /// alternative, or makes the output undefined when there is none, before
    /// the next condition is tested. `GeoSegment.set` copies a segment
    /// whole; from a line it copies only the coefficients and keeps the end
    /// points and the defined flag, so a segment made undefined stays so
    /// until a segment is selected.
    fn conditional_segment(
        &self,
        args: IdList,
        mut state: (Value, Option<(f64, f64, f64)>),
    ) -> (Value, Option<(f64, f64, f64)>) {
        let ids = self.list(args);
        let set = |state: &mut (Value, Option<(f64, f64, f64)>), id: Id| {
            let value = self.stored_value(id);
            *state = match (self.kind(id), value) {
                (_, value) if !value.is_defined() => (Value::Undefined, None),
                (Kind::Segment, value) => (value, self.segment_carrier(id)),
                (_, Value::Line { a, b, c }) if state.0.is_defined() => (state.0, Some((a, b, c))),
                _ => (Value::Undefined, None),
            };
        };
        let (pairs, fallback) = ids.as_chunks::<2>();
        for &[condition, branch] in pairs {
            if self.value(condition) == Value::Bool(true) {
                set(&mut state, branch);
                return state;
            }
            match fallback.first() {
                Some(&last) => set(&mut state, last),
                None => state = (Value::Undefined, None),
            }
        }
        state
    }

    pub(crate) fn circle(&self, id: Id) -> Option<(f64, f64, f64)> {
        match self.value(id) {
            Value::Circle { cx, cy, r } => Some((cx, cy, r)),
            _ => None,
        }
    }

    pub(crate) fn number(&self, id: Id) -> Option<f64> {
        match self.value(id) {
            Value::Number(v) => Some(v),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    /// However often a channel has the names of the object.
    #[test]
    fn a_rename_writes_a_color_channel_once() {
        let mut c = crate::script::load("t_{1} = 0.1\nZ = (9, 9)").unwrap();
        let z = c.id("Z").unwrap();
        let mut style = c.appearance(z).clone();
        style.dynamic.channels[0] = Some("t_1 + t_{1} + t_1".into());
        c.set_appearance(z, style).unwrap();
        c.rename_in_channels(&["t_{1}", "t_1"], "u");
        let channel = c.appearance(z).dynamic.channels[0].as_deref();
        assert_eq!(channel, Some("u + u + u"));
        // One entry for each write.
        assert_eq!(c.channel_words.unwrap()["u"], [(z, 0)]);
    }

    #[test]
    fn a_fixed_length_segment_endpoint_moves_on_its_circle() {
        let mut c = crate::script::load(
            "A = (0, 0)\nn = 2\ns = Segment(A, n)\nC = (1, 1)\nt = Segment(C, 4)",
        )
        .unwrap();
        let a = c.id("A").unwrap();
        let b = c.id("B").unwrap();
        let n = c.id("n").unwrap();
        let s = c.id("s").unwrap();
        let t = c.id("t").unwrap();
        assert_eq!(
            c.value(t),
            Value::Segment {
                x1: 1.0,
                y1: 1.0,
                x2: 5.0,
                y2: 1.0
            }
        );
        assert_eq!(c.point(b), Some((2.0, 0.0)));
        assert!(c.is_movable(b));
        c.move_point(b, 0.0, 4.0).unwrap();
        let (x, y) = c.point(b).unwrap();
        assert!(x.abs() < 1e-12);
        assert_eq!(y, 2.0);
        assert_eq!(
            c.value(s),
            Value::Segment {
                x1: 0.0,
                y1: 0.0,
                x2: x,
                y2: y
            }
        );

        c.set_number(n, 3.0).unwrap();
        c.move_point(a, -2.0, 0.0).unwrap();
        let (x, y) = c.point(b).unwrap();
        assert!((x + 2.0).abs() < 1e-12);
        assert_eq!(y, 3.0);
        assert_eq!(
            c.value(s),
            Value::Segment {
                x1: -2.0,
                y1: 0.0,
                x2: x,
                y2: y
            }
        );
    }

    #[test]
    fn edits_after_redefinitions_match_a_rebuild_in_rank_order() {
        use crate::script::{exec, load};
        use std::collections::BTreeMap;

        for offset in [0, 1, 2] {
            let initial = [
                "O = (0, 0)",
                "c = Circle(O, 5)",
                "A = (-6, 0)",
                "B = (6, 0)",
                "g = Line(A, B)",
                "X = Intersect(g, c, 1)",
                "H = Intersect(c, c, 1)",
                "v: x = 0",
                "Y = Intersect(v, c, 1)",
                "Q = (-6, 0)",
                "R = (-6, 0)",
                "a = 2",
                "b = a + 1",
                "n = 4",
            ];
            let mut c = load(&initial.join("\n")).unwrap();
            let mut definitions = BTreeMap::new();
            let remember = |definitions: &mut BTreeMap<String, String>, line: &str| {
                let name = crate::script::assignment_label(line).unwrap();
                definitions.insert(name.to_owned(), line.to_owned());
            };
            for line in initial {
                remember(&mut definitions, line);
            }
            let check = |c: &Construction, definitions: &BTreeMap<String, String>| {
                let mut ranked: Vec<_> = c.ids().collect();
                ranked.sort_unstable_by_key(|&id| c.evaluation_rank(id));
                let mut fresh = Construction::new();
                for (rank, id) in ranked.into_iter().enumerate() {
                    let label = c.label(id);
                    assert_eq!(c.evaluation_rank(id), rank);
                    let rebuilt = exec(&mut fresh, &definitions[label]).unwrap().unwrap();
                    assert!(
                        c.value(id).identical(&fresh.value(rebuilt)),
                        "{label}: {:?} vs {:?}",
                        c.value(id),
                        fresh.value(rebuilt)
                    );
                    for child in c.direct_dependents(id) {
                        assert!(
                            c.evaluation_rank(child) > rank,
                            "{} -> {}",
                            label,
                            c.label(child)
                        );
                    }
                    for parent in c
                        .reads(id)
                        .into_iter()
                        .filter(|parent| parent.index() < c.len())
                    {
                        assert!(
                            c.direct_dependents(parent).any(|child| child == id),
                            "missing edge {} -> {label}",
                            c.label(parent)
                        );
                    }
                }
            };
            check(&c, &definitions);
            for line in [
                "A = Q + (0, 0)",
                "Q = R + (0, 0)",
                "a = 2 n",
                "A = R + (1, 0)",
            ] {
                exec(&mut c, line).unwrap();
                remember(&mut definitions, line);
                check(&c, &definitions);
            }
            let checkpoint = c.checkpoint();
            exec(&mut c, "unused = 9").unwrap();
            c.rollback(checkpoint).unwrap();
            assert!(exec(&mut c, "a = b + 1").is_err());
            check(&c, &definitions);
            let x = f64::from(offset);
            for (label, y) in [("R", 1.0), ("O", 2.0), ("R", 8.0), ("O", 0.0)] {
                c.move_point(c.id(label).unwrap(), x, y).unwrap();
                remember(&mut definitions, &format!("{label} = ({x}, {y})"));
                check(&c, &definitions);
            }
            c.set_number(c.id("n").unwrap(), x).unwrap();
            remember(&mut definitions, &format!("n = {x}"));
            check(&c, &definitions);
        }
    }

    #[test]
    fn rigid_frame_installs_constraints_in_evaluation_order() {
        let mut c = crate::script::load("A = (0, 0)\nC = (1, 2)\nB = (4, 0)\nn = 2").unwrap();
        for line in ["C = (1, n)", "C = (1, 2)"] {
            crate::script::exec(&mut c, line).unwrap();
        }
        let pivot = c.id("B").unwrap();
        let vertex = c.id("C").unwrap();
        assert!(vertex < pivot && c.evaluation_rank(pivot) < c.evaluation_rank(vertex));
        let checkpoint = c.checkpoint();
        crate::script::exec(&mut c, "p = RigidPolygon(A, B, C)").unwrap();
        assert_eq!(c.rigid_replacements[0].point, pivot);
        assert_eq!(c.rigid_replacements[1].point, vertex);
        c.rollback(checkpoint).unwrap();
        assert!(c.def(vertex).is_free());
    }

    #[test]
    fn rolling_back_rigid_vertices_restores_the_prior_dependency_order() {
        let mut c = crate::script::load(
            "A = (0, 0)\nC = (0, 2)\nS = (8, -2)\nB = Midpoint(C, S)\nn = x(B)",
        )
        .unwrap();
        let (b, s, n) = (c.id("B").unwrap(), c.id("S").unwrap(), c.id("n").unwrap());
        let checkpoint = c.checkpoint();
        crate::script::exec(&mut c, "p = RigidPolygon(A, B, C)").unwrap();
        c.move_point(b, 0.0, 4.0).unwrap();
        assert!(c.number(n).unwrap().abs() < 1e-10);

        c.rollback(checkpoint).unwrap();
        assert!(c.take_look_requests().is_empty());
        c.move_point(s, 12.0, -2.0).unwrap();
        assert_eq!(c.point(b), Some((6.0, 0.0)));
        assert_eq!(c.number(n), Some(6.0));
    }

    #[test]
    fn rolling_back_a_rigid_pivot_restores_its_original_path_and_position() {
        let mut c =
            crate::script::load("A = (0, 0)\nB = Point(xAxis)\nC = (0, 2)\nn = y(B)").unwrap();
        let (b, n) = (c.id("B").unwrap(), c.id("n").unwrap());
        c.move_point(b, 4.0, 0.0).unwrap();
        let checkpoint = c.checkpoint();
        crate::script::exec(&mut c, "p = RigidPolygon(A, B, C)").unwrap();
        c.move_point(b, 0.0, 4.0).unwrap();
        assert_eq!(c.number(n), Some(4.0));

        c.rollback(checkpoint).unwrap();
        assert_eq!(c.point(b), Some((4.0, 0.0)));
        assert_eq!(c.number(n), Some(0.0));
        c.move_point(b, 2.0, 3.0).unwrap();
        assert_eq!(c.point(b), Some((2.0, 0.0)));
    }

    #[test]
    fn a_locus_follows_the_free_inputs_of_its_redefined_point() {
        use crate::script::{exec, load};

        let mut c = load("P = Point(xAxis)\na = 1\nQ = (x(P), a)\nl = Locus(Q, P)\nb = 2").unwrap();
        let b = c.id("b").unwrap();
        let locus = c.id("l").unwrap();
        exec(&mut c, "Q = (x(P), 1 / b)").unwrap();
        assert!(c.direct_dependents(b).any(|id| id == locus));
        for b_value in [2, 0, 4] {
            c.set_number(b, f64::from(b_value)).unwrap();
            let rebuilt = load(&format!(
                "P = Point(xAxis)\nb = {b_value}\nQ = (x(P), 1 / b)\nl = Locus(Q, P)"
            ))
            .unwrap();
            let points = |c: &Construction| c.locus(c.id("l").unwrap()).map(|l| l.points.clone());
            assert_eq!(points(&c), points(&rebuilt));
        }
    }

    #[test]
    fn replacement_preserves_scripts_and_saved_presentation() {
        use crate::kernel::control::{encode_text, ControlScript};
        use crate::script::{self, saved::Property};

        let caption = encode_text("Keep this caption");
        let mut c = script::load(&format!(
            "b = $checkBox(true, {caption})\nd = If(b, 1, 0)\nt = \"first\""
        ))
        .unwrap();
        let b = c.id("b").unwrap();
        let t = c.id("t").unwrap();
        let scripts = vec![ControlScript {
            language: "script".into(),
            event: "update".into(),
            text: "SetValue(n, 2)".into(),
        }];
        Property::ObjectScripts {
            label: "b".into(),
            scripts: scripts.clone(),
        }
        .apply(&mut c)
        .unwrap();
        let style = super::DrawingStyle {
            layer: 4,
            show_label: false,
            line_thickness: 6,
            ..Default::default()
        };
        c.set_drawing_style(b, style);
        script::exec(&mut c, "$textProperties(t, true, 20, 1, 4, 5, world, 2, 3)").unwrap();
        let presentation = c.text_presentation(t).unwrap();

        assert_eq!(script::exec(&mut c, "b = false"), Ok(Some(b)));
        assert_eq!(c.object_scripts("b"), scripts);
        assert_eq!(script::exec(&mut c, r#"t = "second""#), Ok(Some(t)));
        let error = script::exec(&mut c, "b = (1, 1)").unwrap_err();
        assert!(error.contains("a dependent object requires the original kind"));
        assert!(script::exec(&mut c, r#"t = t + "third""#).is_err());
        assert_eq!(c.object_scripts("b"), scripts);
        assert_eq!(c.drawing_style(b), style);
        assert_eq!(c.control(b).unwrap().caption, "Keep this caption");
        assert_eq!(c.text_presentation(t), Some(presentation));
        assert_eq!(c.text(t), Some("second"));
    }

    #[test]
    fn redefinition_moves_edges_in_a_large_child_family() {
        use crate::script;

        let mut c = script::load("b = 1\na = 2").unwrap();
        let a = c.id("a").unwrap();
        let b = c.id("b").unwrap();
        for i in 0..256 {
            script::exec(&mut c, &format!("v{i} = a + 1")).unwrap();
        }
        for i in 0..256 {
            script::exec(&mut c, &format!("v{i} = b + 2")).unwrap();
        }
        assert_eq!(c.children(a).count(), 0);
        assert_eq!(c.children(b).count(), 256);
        let v = c.id("v255").unwrap();
        c.set_number(a, 0.0).unwrap();
        assert_eq!(c.value(v), super::Value::Number(3.0));
        c.set_number(b, 4.0).unwrap();
        assert_eq!(c.value(v), super::Value::Number(6.0));
    }

    use super::*;
    use crate::algo::length;

    #[test]
    fn the_dirty_set_gives_indices_in_order_and_ends_empty() {
        let mut d = DirtySet::default();
        d.fit(10_000);
        for i in [9_999, 70, 5, 4_096, 71, 8_191] {
            d.insert(i);
        }
        d.insert(70);
        let mut got = Vec::new();
        let mut from = 0;
        while let Some(i) = d.pop_first(from) {
            got.push(i);
            from = i + 1;
            if i == 70 {
                // inserted while taking, above the current index
                d.insert(4_097);
            }
        }
        assert_eq!(got, [5, 70, 71, 4_096, 4_097, 8_191, 9_999]);
        assert_eq!(d.len, 0);
        assert!(d.levels[0].iter().all(|&w| w == 0));
        d.fit(300_000);
        assert_eq!(
            d.levels.iter().map(Vec::len).collect::<Vec<_>>(),
            [4_688, 74, 2, 1]
        );
        d.insert(299_999);
        assert_eq!(d.pop_first(3), Some(299_999));
        assert_eq!(d.pop_first(3), None);
    }

    fn pt(c: &mut Construction, label: &str, x: f64, y: f64) -> Id {
        c.add(label, Def::FreePoint { x, y }).unwrap()
    }

    fn xy(c: &Construction, id: Id) -> (f64, f64) {
        match c.value(id) {
            Value::Point { x, y } => (x, y),
            other => panic!("{} is not a defined point: {other:?}", c.label(id)),
        }
    }

    fn dist(c: &Construction, p: Id, q: Id) -> f64 {
        let (x1, y1) = xy(c, p);
        let (x2, y2) = xy(c, q);
        length(x2 - x1, y2 - y1)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// Triangle ABC with its circumcentre built from two perpendicular bisectors.
    fn circumcentre() -> (Construction, [Id; 3], Id) {
        let mut c = Construction::new();
        let a = pt(&mut c, "A", 0.0, 0.0);
        let b = pt(&mut c, "B", 6.0, 0.0);
        let cc = pt(&mut c, "C", 2.0, 5.0);
        let ab = c.add("c", Def::Segment(a, b)).unwrap();
        let ac = c.add("b", Def::Segment(a, cc)).unwrap();
        let mab = c.add("Mc", Def::Midpoint(a, b)).unwrap();
        let mac = c.add("Mb", Def::Midpoint(a, cc)).unwrap();
        let s1 = c
            .add(
                "sc",
                Def::Perpendicular {
                    through: mab,
                    to: ab,
                },
            )
            .unwrap();
        let s2 = c
            .add(
                "sb",
                Def::Perpendicular {
                    through: mac,
                    to: ac,
                },
            )
            .unwrap();
        let o = c.add("O", Def::IntersectLines(s1, s2)).unwrap();
        (c, [a, b, cc], o)
    }

    #[test]
    fn circumcentre_is_equidistant_and_follows_a_drag() {
        let (mut c, [a, b, cc], o) = circumcentre();
        let check = |c: &Construction| {
            let r = dist(c, o, a);
            assert!(close(r, dist(c, o, b)));
            assert!(close(r, dist(c, o, cc)));
        };
        check(&c);
        let before = xy(&c, o);

        c.move_point(a, -1.0, 2.0).unwrap();
        check(&c);
        assert_ne!(before, xy(&c, o));
    }

    #[test]
    fn line_meets_circle_in_order_along_the_line() {
        let mut c = Construction::new();
        let o = pt(&mut c, "O", 0.0, 0.0);
        let r = pt(&mut c, "R", 5.0, 0.0);
        let p = pt(&mut c, "P", -10.0, 3.0);
        let q = pt(&mut c, "Q", 10.0, 3.0);
        let k = c
            .add(
                "k",
                Def::CircleThrough {
                    center: o,
                    through: r,
                },
            )
            .unwrap();
        let l = c.add("l", Def::Line(p, q)).unwrap();
        let x0 = c
            .add(
                "X0",
                Def::IntersectLineCircle {
                    line: l,
                    circle: k,
                    which: 0,
                },
            )
            .unwrap();
        let x1 = c
            .add(
                "X1",
                Def::IntersectLineCircle {
                    line: l,
                    circle: k,
                    which: 1,
                },
            )
            .unwrap();

        let (ax, ay) = xy(&c, x0);
        let (bx, by) = xy(&c, x1);
        assert!(close(ax, -4.0) && close(ay, 3.0));
        assert!(close(bx, 4.0) && close(by, 3.0));
    }

    #[test]
    fn tangent_line_still_touches_the_circle() {
        let mut c = Construction::new();
        let o = pt(&mut c, "O", 0.0, 0.0);
        let r = pt(&mut c, "R", 5.0, 0.0);
        let p = pt(&mut c, "P", -10.0, 5.0);
        let q = pt(&mut c, "Q", 10.0, 5.0);
        let k = c
            .add(
                "k",
                Def::CircleThrough {
                    center: o,
                    through: r,
                },
            )
            .unwrap();
        let l = c.add("l", Def::Line(p, q)).unwrap();
        let t = c
            .add(
                "T",
                Def::IntersectLineCircle {
                    line: l,
                    circle: k,
                    which: 0,
                },
            )
            .unwrap();
        let (x, y) = xy(&c, t);
        assert!(close(x, 0.0) && close(y, 5.0));
    }

    #[test]
    fn circles_lose_and_regain_their_intersection() {
        let mut c = Construction::new();
        let o1 = pt(&mut c, "O1", 0.0, 0.0);
        let o2 = pt(&mut c, "O2", 8.0, 0.0);
        let r = c.add("r", Def::Number(5.0)).unwrap();
        let k1 = c
            .add(
                "k1",
                Def::CircleRadius {
                    center: o1,
                    radius: r,
                },
            )
            .unwrap();
        let k2 = c
            .add(
                "k2",
                Def::CircleRadius {
                    center: o2,
                    radius: r,
                },
            )
            .unwrap();
        let p = c
            .add(
                "P",
                Def::IntersectCircles {
                    c1: k1,
                    c2: k2,
                    which: 0,
                    special: None,
                },
            )
            .unwrap();
        let q = c
            .add(
                "Q",
                Def::IntersectCircles {
                    c1: k1,
                    c2: k2,
                    which: 1,
                    special: None,
                },
            )
            .unwrap();
        let m = c.add("M", Def::Midpoint(p, q)).unwrap();

        let (px, py) = xy(&c, p);
        let (qx, qy) = xy(&c, q);
        assert!(close(px, 4.0) && close(py, 3.0));
        assert!(close(qx, 4.0) && close(qy, -3.0));

        // Too far apart: the points and everything built on them vanish.
        c.move_point(o2, 20.0, 0.0).unwrap();
        assert_eq!(c.value(p), Value::Undefined);
        assert_eq!(c.value(q), Value::Undefined);
        assert_eq!(c.value(m), Value::Undefined);

        // Still apart: k2 changes, P and Q stay undefined, so M is not touched.
        assert_eq!(c.move_point(o2, 21.0, 0.0).unwrap(), 3);

        // Back in range: everything is defined again.
        c.move_point(o2, 8.0, 0.0).unwrap();
        let (mx, my) = xy(&c, m);
        assert!(close(mx, 4.0) && close(my, 0.0));

        // A smaller radius also separates them.
        c.set_number(r, 1.0).unwrap();
        assert_eq!(c.value(m), Value::Undefined);
    }

    #[test]
    fn only_descendants_are_recomputed() {
        let mut c = Construction::new();
        let a = pt(&mut c, "A", 0.0, 0.0);
        let b = pt(&mut c, "B", 4.0, 0.0);
        let cc = pt(&mut c, "C", 1.0, -3.0);
        let d = pt(&mut c, "D", 1.0, 3.0);
        let e = pt(&mut c, "E", 9.0, 9.0);
        let f = pt(&mut c, "F", 7.0, 7.0);
        let l = c.add("l", Def::Line(a, b)).unwrap();
        let m = c.add("m", Def::Line(cc, d)).unwrap();
        let x = c.add("X", Def::IntersectLines(l, m)).unwrap();
        c.add("G", Def::Midpoint(e, f)).unwrap();

        assert_eq!(c.move_point(cc, 2.0, -3.0).unwrap(), 2); // m, X
        assert_eq!(c.move_point(a, 0.0, 1.0).unwrap(), 2); // l, X
        assert_eq!(c.move_point(e, 5.0, 5.0).unwrap(), 1); // G
        assert_eq!(c.move_point(e, 5.0, 5.0).unwrap(), 0); // no change
        assert!(c.value(x).is_defined());
    }

    #[test]
    fn a_conditional_segment_takes_the_coefficients_of_a_selected_line() {
        let mut c = crate::script::load(
            "n = -1\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nr = Segment(A, B)\n\
             g = Line(A, C)\ns = If(n > 0, r, g)",
        )
        .unwrap();
        let (n, b, s) = (c.id("n").unwrap(), c.id("B").unwrap(), c.id("s").unwrap());
        // The copy of `r` made at creation keeps its end points.
        let kept = Value::Segment {
            x1: 0.0,
            y1: 0.0,
            x2: 4.0,
            y2: 0.0,
        };
        assert_eq!(c.value(s), kept);
        assert_eq!(c.raw_carrier(s), Some((-3.0, 0.0, 0.0)));
        c.move_point(b, 5.0, 1.0).unwrap();
        assert_eq!(c.value(s), kept);
        c.set_number(n, 1.0).unwrap();
        assert_eq!(
            c.value(s),
            Value::Segment {
                x1: 0.0,
                y1: 0.0,
                x2: 5.0,
                y2: 1.0
            }
        );
        assert_eq!(c.raw_carrier(s), Some((-1.0, 5.0, 0.0)));
        assert_eq!(c.segment_carrier(s), None);
    }

    #[test]
    fn a_conditional_segment_without_an_else_stays_undefined_for_a_line() {
        let mut c = crate::script::load(
            "n = -2\nA = (0, 0)\nB = (4, 0)\nC = (0, 3)\nr = Segment(A, B)\n\
             g = Line(A, C)\ns = If(n > 0, r, n > -5, g)",
        )
        .unwrap();
        let (n, s) = (c.id("n").unwrap(), c.id("s").unwrap());
        // The false first condition made the copy undefined before `g` was set.
        assert_eq!(c.value(s), Value::Undefined);
        c.set_number(n, 1.0).unwrap();
        assert!(c.value(s).is_defined());
        c.set_number(n, -2.0).unwrap();
        assert_eq!(c.value(s), Value::Undefined);
    }

    #[test]
    fn outlying_intersections_follow_the_limited_path_that_allows_them() {
        let mut c = crate::script::load(concat!(
            "A = (0, 0)\nB = (4, 0)\ns = Segment(A, B)\n",
            "C = (6, -3)\nD = (6, 3)\ng = Line(C, D)\n",
            "P = Intersect(s, g)\nQ = Distance(P, A)\n",
        ))
        .unwrap();
        let (s, p, q, a, g) = (
            c.id("s").unwrap(),
            c.id("P").unwrap(),
            c.id("Q").unwrap(),
            c.id("A").unwrap(),
            c.id("g").unwrap(),
        );
        assert_eq!(c.value(p), Value::Undefined);
        assert!(!c.allow_outlying_intersections(s));
        // The objects that read the segment follow the edit.
        assert_eq!(c.set_allow_outlying_intersections(s, true).unwrap(), 2);
        assert_eq!(c.value(p), Value::Point { x: 6.0, y: 0.0 });
        assert_eq!(c.value(q), Value::Number(6.0));
        assert_eq!(c.set_allow_outlying_intersections(s, true).unwrap(), 0);
        assert_eq!(c.set_allow_outlying_intersections(s, false).unwrap(), 2);
        assert_eq!(c.value(p), Value::Undefined);
        assert_eq!(c.value(q), Value::Undefined);
        // Only a segment, ray, arc or sector has the flag.
        assert!(matches!(
            c.set_allow_outlying_intersections(a, true),
            Err(Error::WrongKind {
                found: Kind::Point,
                ..
            })
        ));
        assert!(matches!(
            c.set_allow_outlying_intersections(g, true),
            Err(Error::WrongKind {
                found: Kind::Line,
                ..
            })
        ));
        assert_eq!(
            c.set_allow_outlying_intersections(Id(c.len()), true),
            Err(Error::UnknownObject)
        );
        // The script states the flag as a saved property of the object.
        let property = |label: &str, allowed| {
            crate::script::saved::Property::OutlyingIntersections {
                label: label.into(),
                allowed,
            }
            .to_string()
        };
        assert_eq!(property("s", true), "$outlyingIntersections(_73, true)");
        assert_eq!(crate::script::exec(&mut c, &property("s", true)), Ok(None));
        assert!(c.allow_outlying_intersections(s));
        assert_eq!(c.value(p), Value::Point { x: 6.0, y: 0.0 });
        assert!(crate::script::exec(&mut c, &property("g", true)).is_err());
        assert!(crate::script::exec(&mut c, "$outlyingIntersections(_73, maybe)").is_err());
        assert_eq!(crate::script::exec(&mut c, &property("s", false)), Ok(None));
        assert!(!c.allow_outlying_intersections(s));
        assert_eq!(c.value(p), Value::Undefined);
        // Rolling back to before an object removes its flag with it.
        let checkpoint = c.checkpoint();
        crate::script::exec(&mut c, "t = Segment(C, D)").unwrap();
        let t = c.id("t").unwrap();
        c.set_allow_outlying_intersections(t, true).unwrap();
        c.rollback(checkpoint).unwrap();
        assert!(!c.exists(t));
        crate::script::exec(&mut c, "t = Segment(C, D)").unwrap();
        assert!(!c.allow_outlying_intersections(c.id("t").unwrap()));
    }

    #[test]
    fn an_image_of_a_limited_path_keeps_its_outlying_intersections() {
        let mut c = crate::script::load(concat!(
            "A = (0, 0)\nB = (4, 0)\ns = Segment(A, B)\nO = (0, 1)\nU = (0, 3)\n",
            "m = Line(O, U)\nk = CircularArc(A, B, (0, 4))\nw = Vector((1, 1))\n",
        ))
        .unwrap();
        let (s, k) = (c.id("s").unwrap(), c.id("k").unwrap());
        c.set_allow_outlying_intersections(s, true).unwrap();
        let image = |c: &mut Construction, line: &str| {
            crate::script::exec(c, line)
                .unwrap_or_else(|e| panic!("{line}: {e}"))
                .unwrap_or_else(|| panic!("{line} made no object"))
        };
        let t = image(&mut c, "t = Reflect(s, m)");
        assert_eq!(c.kind(t), Kind::Segment);
        assert!(c.allow_outlying_intersections(t));
        // The arc does not allow them, so neither does its image.
        let l = image(&mut c, "l = Reflect(k, m)");
        assert_eq!(c.kind(l), Kind::Arc);
        assert!(!c.allow_outlying_intersections(l));
        c.set_allow_outlying_intersections(k, true).unwrap();
        let u = image(&mut c, "u = Translate(k, w)");
        assert!(c.allow_outlying_intersections(u));
        // The image in a point keeps it too.
        let v = image(&mut c, "v = Mirror(s, A)");
        assert_eq!(c.kind(v), Kind::Segment);
        assert!(c.allow_outlying_intersections(v));
        // The flag was read when the image was made: the original moves on.
        c.set_allow_outlying_intersections(k, false).unwrap();
        assert!(c.allow_outlying_intersections(u));
    }

    #[test]
    fn a_hidden_checkbox_has_its_corners_at_the_view_origin() {
        let c = crate::script::load(
            "b = true\nP = Vertex(b, 3)\nQ = Vertex(b, 5)\nR = Vertex(1 > 0, 1)",
        )
        .unwrap();
        let [xmin, _, _, ymax, _, _] = c.view();
        assert_eq!(
            c.value(c.id("P").unwrap()),
            Value::Point { x: xmin, y: ymax }
        );
        assert_eq!(c.value(c.id("Q").unwrap()), Value::Undefined);
        assert_eq!(c.value(c.id("R").unwrap()), Value::Undefined);
    }

    #[test]
    fn parallel_lines_have_no_intersection() {
        let mut c = Construction::new();
        let a = pt(&mut c, "A", 0.0, 0.0);
        let b = pt(&mut c, "B", 4.0, 1.0);
        let p = pt(&mut c, "P", 0.0, 2.0);
        let l = c.add("l", Def::Line(a, b)).unwrap();
        let m = c.add("m", Def::Parallel { through: p, to: l }).unwrap();
        let x = c.add("X", Def::IntersectLines(l, m)).unwrap();
        assert_eq!(c.value(x), Value::Undefined);
    }

    #[test]
    fn lines_hold_geogebra_raw_coefficients() {
        let mut c = Construction::new();
        let a = pt(&mut c, "A", 1.0, 2.0);
        let b = pt(&mut c, "B", 4.0, 6.0);
        let p = pt(&mut c, "P", 0.0, 1.0);
        let l = c.add("l", Def::Line(a, b)).unwrap();
        let s = c.add("s", Def::Segment(a, b)).unwrap();
        let q = c.add("q", Def::Parallel { through: p, to: s }).unwrap();
        // `GeoVec3D.lineThroughPoints`: (Ay - By, Bx - Ax, Ax By - Ay Bx).
        assert_eq!(
            c.value(l),
            Value::Line {
                a: -4.0,
                b: 3.0,
                c: -2.0
            }
        );
        assert_eq!(c.raw_line(l), Some((-4.0, 3.0, -2.0)));
        assert_eq!(c.raw_carrier(s), Some((-4.0, 3.0, -2.0)));
        assert_eq!(c.raw_line(s), None);
        assert_eq!(c.raw_carrier(q), Some((-4.0, 3.0, -3.0)));
        // The unit form keeps the orientation.
        let (ua, ub, uc) = c.line(l).unwrap();
        assert!(close(ua, -0.8) && close(ub, 0.6) && close(uc, -0.4));
        let (sa, sb, sc) = c.carrier(s).unwrap();
        assert!(close(sa, ua) && close(sb, ub) && close(sc, uc));
        assert_eq!(c.value(l).unit_line(), c.line(l));
        assert_eq!(c.value(a).unit_line(), None);
    }

    #[test]
    fn a_line_is_undefined_when_both_raw_coefficients_are_tiny() {
        // GeoGebra's `GeoLine.isDefined` tests x and y against 1e-8.
        let mut c = Construction::new();
        let a = pt(&mut c, "A", 0.0, 0.0);
        let b = pt(&mut c, "B", 1.0, 1.0);
        let l = c.add("l", Def::Line(a, b)).unwrap();
        let s = c.add("s", Def::Segment(a, b)).unwrap();
        let p = c
            .add("p", Def::Perpendicular { through: b, to: s })
            .unwrap();
        c.move_point(b, 5e-9, -5e-9).unwrap();
        assert_eq!(c.value(l), Value::Undefined);
        assert_eq!(c.value(p), Value::Undefined);
        assert_eq!(c.raw_carrier(s), Some((5e-9, 5e-9, 0.0)));
        c.move_point(b, 2e-8, 0.0).unwrap();
        assert!(c.value(l).is_defined() && c.value(p).is_defined());
    }

    #[test]
    fn perpendiculars_are_rescaled_by_powers_of_two() {
        // `AlgoOrthoLinePointLine` keeps some coefficient within [1e-2, 1e7].
        let mut c = Construction::new();
        let a = pt(&mut c, "A", 0.0, 0.0);
        let b = pt(&mut c, "B", 0.001, 0.0);
        let p = pt(&mut c, "P", 0.0, 0.0);
        let l = c.add("l", Def::Line(a, b)).unwrap();
        let n = c
            .add("n", Def::Perpendicular { through: p, to: l })
            .unwrap();
        // l is (0, 0.001, 0); the perpendicular (-0.001, 0, 0) doubles to
        // (-0.016, 0, 0).
        assert_eq!(c.raw_line(n), Some((-0.016, 0.0, 0.0)));
        // Only when all three leave the range: (-3e7, 3e7, 0) through
        // (0, 0) gives (-3e7, -3e7, 0), kept as it is...
        c.move_point(b, 3e7, 3e7).unwrap();
        assert_eq!(c.raw_line(n), Some((-3e7, -3e7, 0.0)));
        // ...and through (1, 0) gives (-3e7, -3e7, 3e7), halved twice.
        c.move_point(p, 1.0, 0.0).unwrap();
        assert_eq!(c.raw_line(n), Some((-7.5e6, -7.5e6, 7.5e6)));
    }

    #[test]
    fn listed_parents_are_parents_and_a_rejected_list_is_removed() {
        use crate::algo::polygon::PolygonDef;
        let mut c = Construction::new();
        let p: Vec<Id> = (0..6)
            .map(|i| pt(&mut c, &format!("P{i}"), i as f64, (i * i) as f64))
            .collect();
        let k = c
            .add(
                "k",
                Def::CircleThrough {
                    center: p[0],
                    through: p[1],
                },
            )
            .unwrap();
        let area = |list| Def::Polygon(PolygonDef::AreaPoints(list));
        // a circle in the list: rejected, and the list is not kept
        assert!(matches!(
            c.add_with_list("bad", &[p[0], p[1], k, p[2], p[3]], area),
            Err(Error::WrongKind { .. })
        ));
        assert!(c.lists.is_empty());
        // P1 twice: still one child of P1
        let a = c
            .add_with_list("a", &[p[0], p[1], p[2], p[1], p[4], p[5]], area)
            .unwrap();
        assert_eq!(c.lists.len(), 6);
        assert_eq!(c.children(p[1]).collect::<Vec<_>>(), &[k, a]);
        assert_eq!(c.children(p[3]).collect::<Vec<_>>(), Vec::<Id>::new());
        let list = c.def(a).list().unwrap();
        assert_eq!(list.len(), 6);
        assert_eq!(c.list(list), &[p[0], p[1], p[2], p[1], p[4], p[5]]);
        let before = c.value(a);
        assert_eq!(c.move_point(p[5], 10.0, -3.0).unwrap(), 1);
        assert_ne!(c.value(a), before);
        assert_eq!(c.move_point(p[3], 10.0, -3.0).unwrap(), 0);
        // a handle this construction did not give out
        let mut other = Construction::new();
        pt(&mut other, "Q", 0.0, 0.0);
        assert_eq!(other.list(list), Vec::<Id>::new());
        assert_eq!(other.add("a", c.def(a)), Err(Error::UnknownObject));
        // a copy in the same construction may share the list
        let b = c.add("b", c.def(a)).unwrap();
        assert_eq!(c.value(b), c.value(a));
        assert_eq!(c.children(p[1]).collect::<Vec<_>>(), &[k, a, b]);
    }

    #[test]
    fn invalid_input_is_rejected() {
        let mut c = Construction::new();
        let a = pt(&mut c, "A", 0.0, 0.0);
        let b = pt(&mut c, "B", 1.0, 0.0);
        let k = c
            .add(
                "k",
                Def::CircleThrough {
                    center: a,
                    through: b,
                },
            )
            .unwrap();
        let m = c.add("M", Def::Midpoint(a, b)).unwrap();

        assert!(matches!(
            c.add("l", Def::Line(a, k)),
            Err(Error::WrongKind { .. })
        ));
        assert_eq!(
            c.add("A", Def::FreePoint { x: 1.0, y: 1.0 }),
            Err(Error::DuplicateLabel("A".into()))
        );
        assert_eq!(c.move_point(m, 1.0, 1.0), Err(Error::NotFree("M".into())));
        assert_eq!(c.move_point(a, f64::NAN, 0.0), Err(Error::NotFinite));
        // A rejected object leaves the construction untouched.
        assert_eq!(c.len(), 4);
    }

    /// Everything a rejected line or a rollback must leave as it was.
    #[derive(Debug, PartialEq)]
    struct Snapshot {
        labels: Vec<String>,
        by_label: Vec<(String, Id)>,
        children: Vec<Children>,
        lists: Vec<Id>,
        values: Vec<Value>,
    }

    fn snapshot(c: &Construction) -> Snapshot {
        let mut by_label: Vec<_> = c.by_label.iter().map(|(l, &id)| (l.clone(), id)).collect();
        by_label.sort();
        Snapshot {
            labels: c.labels.clone(),
            by_label,
            children: c.children.clone(),
            lists: c.lists.clone(),
            values: c.values.clone(),
        }
    }

    #[test]
    fn rollback_unregisters_a_saved_text_anchor() {
        use super::text::{TextOverrides, TextPosition};

        let mut c = crate::script::load("A = (0, 0)").unwrap();
        let a = c.id("A").unwrap();
        let at = c.checkpoint();
        let t = crate::script::exec(&mut c, r#"t = "abc""#)
            .unwrap()
            .unwrap();
        c.apply_text_properties(
            t,
            TextOverrides {
                position: Some(TextPosition::Point(a)),
                ..TextOverrides::default()
            },
        )
        .unwrap();
        assert_eq!(c.direct_dependents(a).collect::<Vec<_>>(), [t]);

        c.rollback(at).unwrap();
        assert_eq!(c.move_point(a, 1.0, 1.0), Ok(0));
        assert!(c.id("t").is_none());
    }

    #[test]
    fn rollback_removes_objects_edges_labels_and_lists() {
        use crate::algo::polygon::PolygonDef;
        let mut c = Construction::new();
        let p: Vec<Id> = (0..5)
            .map(|i| pt(&mut c, &format!("P{i}"), i as f64, (i * i) as f64))
            .collect();
        let area = |list| Def::Polygon(PolygonDef::AreaPoints(list));
        c.add_with_list("a", &p, area).unwrap();
        c.add("s", Def::Segment(p[0], p[1])).unwrap();
        let before = snapshot(&c);
        let at = c.checkpoint();
        let poly = c
            .add_with_list("q", &[p[0], p[2], p[4]], |l| {
                Def::Polygon(PolygonDef::Polygon(l))
            })
            .unwrap();
        c.add("t", Def::Segment(p[2], p[4])).unwrap();
        c.add("r", Def::Polygon(PolygonDef::Area(poly))).unwrap();
        c.add_with_list("b", &[p[1], p[1], p[3], p[4], p[0]], area)
            .unwrap();
        assert_ne!(snapshot(&c), before);
        c.rollback(at).unwrap();
        assert_eq!(snapshot(&c), before);
        assert_eq!(c.hints.len(), c.len());
        assert_eq!(c.len(), 7);
        assert_eq!(c.id("q"), None);
        // the construction still works after a rollback
        let t = c.add("t", Def::Segment(p[3], p[4])).unwrap();
        assert_eq!(
            c.children(p[3]).collect::<Vec<_>>(),
            &[c.id("a").unwrap(), t]
        );
        assert_eq!(c.move_point(p[3], 1.0, 1.0).unwrap(), 2);
    }

    #[test]
    fn a_checkpoint_from_before_a_rollback_is_refused_and_changes_nothing() {
        use crate::script::{exec, load};
        let mut c = load("A = (0, 0)\nB = (4, 0)\n").unwrap();
        let early = c.checkpoint();
        for line in ["C = (2, 3)", "n = 1 + 2", "q = Polygon(A, B, C)"] {
            exec(&mut c, line).unwrap();
        }
        let late = c.checkpoint();
        c.rollback(early).unwrap();
        // More objects, expressions and lists than `late` had.
        for line in [
            "C = (1, 1)",
            "m = 3 * 4",
            "r = Polygon(A, B, C)",
            "s = Segment(A, B)",
            "t = m + 6",
            "u = Polygon(A, C, B)",
        ] {
            exec(&mut c, line).unwrap();
        }
        assert!(c.len() > late.len && c.lists.len() > late.lists);
        assert!(c.exprs.len() > late.exprs);
        let before = snapshot(&c);
        let exprs = c.exprs.len();
        assert_eq!(c.rollback(late), Err(StaleCheckpoint));
        assert_eq!(snapshot(&c), before);
        assert_eq!(c.exprs.len(), exprs);
        // Everything still works: the expressions and the lists that the
        // refused rollback would have cut.
        let a = c.id("A").unwrap();
        c.move_point(a, -2.0, 0.0).unwrap();
        assert_eq!(c.value(c.id("t").unwrap()), Value::Number(18.0));
        assert!(matches!(c.value(c.id("u").unwrap()), Value::Polygon { .. }));
        // A checkpoint taken after the rollback is good, once.
        let fresh = c.checkpoint();
        exec(&mut c, "v = 7").unwrap();
        c.rollback(fresh.clone()).unwrap();
        assert_eq!(c.id("v"), None);
        assert_eq!(c.rollback(fresh), Err(StaleCheckpoint));
        // Even a checkpoint that the last rollback did not cut is stale.
        let first = c.checkpoint();
        exec(&mut c, "w = 1").unwrap();
        let second = c.checkpoint();
        exec(&mut c, "k = 2").unwrap();
        c.rollback(second).unwrap();
        assert_eq!(c.rollback(first), Err(StaleCheckpoint));
        assert!(c.id("w").is_some());
    }

    #[test]
    fn a_checkpoint_longer_than_the_construction_is_refused() {
        use crate::script::load;
        let long = load("A = (0, 0)\nB = (1, 0)\nn = 2 + 2\n").unwrap();
        let mut short = load("A = (0, 0)\n").unwrap();
        let before = snapshot(&short);
        assert_eq!(short.rollback(long.checkpoint()), Err(StaleCheckpoint));
        assert_eq!(snapshot(&short), before);
    }

    #[test]
    fn an_all_or_nothing_step_keeps_the_callers_checkpoint_valid() {
        use crate::script::exec;
        let mut c = Construction::new();
        exec(&mut c, "A = (0, 0)").unwrap();
        let outer = c.checkpoint();
        exec(&mut c, "B = (1, 0)").unwrap();
        // What a command that makes several objects does when one fails.
        let inner = c.checkpoint();
        exec(&mut c, "C = (2, 0)").unwrap();
        c.discard_since(inner);
        assert_eq!(c.id("C"), None);
        c.rollback(outer).unwrap();
        assert_eq!((c.len(), c.id("B")), (1, None));
    }

    #[test]
    fn rollback_restores_a_circle_before_the_protocol_advanced() {
        let mut c = crate::script::load(
            "O = (0, 0)
s = ConstructionStep()
r = If(s > 6, 3, -2)
\
             k = Circle(O, r)
j = Circle(O, 3)
t = AreEqual(k, j)
",
        )
        .unwrap();
        let t = c.id("t").unwrap();
        assert_eq!(c.value(t), Value::Bool(false));
        let checkpoint = c.checkpoint();
        crate::script::exec(&mut c, "P = (1, 1)").unwrap();
        assert_eq!(c.value(t), Value::Bool(true));
        c.rollback(checkpoint).unwrap();
        assert_eq!(c.value(t), Value::Bool(false));
    }

    #[test]
    fn rollback_restores_inequality_helpers_before_the_protocol_advanced() {
        let mut c = crate::script::load(concat!(
            "s = ConstructionStep()\na = 0\nn = If(s > 5, 0.5, a)\n",
            "q(x,y) = n*y > x^n && x > 4 && y > 0\nP = Vertex(q)",
        ))
        .unwrap();
        let a = c.id("a").unwrap();
        let p = c.id("P_{1}").unwrap();
        let checkpoint = c.checkpoint();
        crate::script::exec(&mut c, "Z = (1, 1)").unwrap();
        assert_eq!(c.number(c.id("n").unwrap()), Some(0.5));

        c.rollback(checkpoint).unwrap();
        assert_eq!(c.number(c.id("n").unwrap()), Some(0.0));
        c.set_number(a, 2.0).unwrap();
        assert_eq!(c.point(p), Some((4.0, 8.0)));
    }

    #[test]
    fn rollback_restores_inequality_helpers_changed_in_an_optimizer_sweep() {
        let mut c = crate::script::load(concat!(
            "s = ConstructionStep()\nb = 36\na = Slider(0, sqrt(b))\n",
            "m = Minimize((a - 3)^2, a)\ng = 0\n",
            "n = If(g > 0, g, If(IsDefined(m), 0, 0.5))\n",
            "q(x,y) = n*y > x^n && x > 4 && y > 0\nP = Vertex(q)\n",
            "t = Slider(0, 6)\no = Minimize((t - 1 - s/100)^2, t)",
        ))
        .unwrap();
        let [b, m, g, n, p] = ["b", "m", "g", "n", "P_{1}"].map(|label| c.id(label).unwrap());
        c.set_number(b, -1.0).unwrap();
        assert_eq!(c.number(m), Some(3.0));
        let checkpoint = c.checkpoint();

        crate::script::exec(&mut c, "Z = (1, 1)").unwrap();
        assert_eq!(c.number(n), Some(0.5));
        c.rollback(checkpoint).unwrap();
        c.set_number(g, 2.0).unwrap();
        assert_eq!(c.point(p), Some((4.0, 8.0)));
    }

    #[test]
    fn rollback_leaves_an_unrelated_placed_path_point_alone() {
        let mut c = crate::script::load(
            "s = ConstructionStep()\nO = (0, 0)\nr = 2\nk = Circle(O, r)\nQ = Point(k)",
        )
        .unwrap();
        let q = c.id("Q").unwrap();
        c.set_number(c.id("r").unwrap(), -2.0).unwrap();
        c.move_point(q, 0.0, 10.0).unwrap();
        let placed = c.point(q).unwrap();
        assert_eq!(placed.1, 2.0);
        let checkpoint = c.checkpoint();
        crate::script::exec(&mut c, "P = (1, 1)").unwrap();
        c.rollback(checkpoint).unwrap();
        assert_eq!(c.point(q), Some(placed));
    }

    #[test]
    fn nested_checkpoints_restore_a_protocol_dependents_placement() {
        let mut c = crate::script::load(
            "s = ConstructionStep()\nO = (0, 0)\nr = If(s < 6, 2, 5 - s)\n             k = Circle(O, r)\nQ = Point(k)\nP = (1, 1)",
        )
        .unwrap();
        let q = c.id("Q").unwrap();
        c.move_point(q, 0.0, 10.0).unwrap();
        let placed = c.point(q).unwrap();
        let outer = c.checkpoint();
        crate::script::exec(&mut c, "B = (2, 2)").unwrap();
        assert_eq!(c.point(q), None);
        let inner = c.checkpoint();
        crate::script::exec(&mut c, "C = (3, 3)").unwrap();
        c.discard_since(inner);
        assert_eq!(c.point(q), None);
        c.rollback(outer).unwrap();
        assert_eq!(c.point(q), Some(placed));
    }

    #[test]
    fn point_appearance_skips_unrelated_protocol_checkpoints() {
        use std::fmt::Write;

        let mut script = String::new();
        let labels: Vec<_> = (0..512).map(|i| format!("P_{{{i}}}")).collect();
        for label in &labels {
            writeln!(script, "{label} = (2, 1)").unwrap();
        }
        for i in 0..1000 {
            writeln!(script, "c_{{{i}}} = ConstructionStep()").unwrap();
        }
        let mut c = crate::script::load(&script).unwrap();
        let before = PROTOCOL_CHECKPOINT_VISITS.with(std::cell::Cell::get);
        for label in labels {
            let point = c.id(&label).unwrap();
            let style = appearance::Appearance {
                point_size: Some(8),
                ..Default::default()
            };
            c.set_appearance(point, style).unwrap();
        }
        assert_eq!(
            PROTOCOL_CHECKPOINT_VISITS.with(std::cell::Cell::get),
            before
        );
    }

    #[test]
    fn checkpoints_ignore_unrelated_geometry_during_ten_thousand_appends() {
        let mut c =
            crate::script::load("s = ConstructionStep()\nO = (0, 0)\nk = Circle(O, 2)").unwrap();
        for i in 0..10_000 {
            let checkpoint = c.checkpoint();
            assert!(checkpoint.protocol.is_none());
            c.add(&format!("P{i}"), Def::FreePoint { x: 1.0, y: 2.0 })
                .unwrap();
        }
        assert_eq!(c.number(c.id("s").unwrap()), Some(10_003.0));
    }

    #[test]
    fn redefining_the_radius_rebuilds_the_circle_record() {
        let mut c = crate::script::load(
            "O = (0, 0)
r = 2
k = Circle(O, r)
j = Circle(O, 2)
\
             m = 1
t = AreEqual(k, j)
",
        )
        .unwrap();
        let t = c.id("t").unwrap();
        assert_eq!(c.value(t), Value::Bool(true));
        crate::script::exec(&mut c, "r = -m").unwrap();
        assert_eq!(c.value(t), Value::Bool(false));
    }

    #[test]
    fn rollback_restores_step_indices_readers_and_dependents() {
        for rollback in [false, true] {
            let mut c = crate::script::load(
                "s = ConstructionStep()\nA = (0, 0)\na = ConstructionStep(A)\nd = 2 * s\n",
            )
            .unwrap();
            let s = c.id("s").unwrap();
            let a = c.id("a").unwrap();
            let d = c.id("d").unwrap();
            c.set_construction_step(1.0);
            let checkpoint = c.checkpoint();

            crate::script::exec(&mut c, "B = (1, 1)").unwrap();
            let abandoned = crate::script::exec(&mut c, "t = ConstructionStep()")
                .unwrap()
                .unwrap();
            assert_eq!(c.number(a), Some(4.0));
            assert_eq!(c.number(d), Some(6.0));
            c.set_construction_step(f64::INFINITY);
            assert_eq!(c.number(s), Some(6.0));

            if rollback {
                c.rollback(checkpoint).unwrap();
            } else {
                c.discard_since(checkpoint);
            }
            assert_eq!(c.step(), 0);
            assert_eq!(c.number(s), Some(1.0));
            assert_eq!(c.number(a), Some(2.0));
            assert_eq!(c.number(d), Some(2.0));
            assert_eq!(c.protocol, [s.0, a.0]);

            c.add("b", Def::Number(4.0)).unwrap();
            assert_eq!(c.add("q", Def::Number(7.0)), Ok(abandoned));
            c.set_construction_step(f64::INFINITY);
            assert_eq!(c.number(abandoned), Some(7.0));
            assert_eq!(c.number(d), Some(12.0));
        }
    }

    #[test]
    fn a_rejected_line_with_several_objects_changes_nothing() {
        use crate::script::{exec, load};
        let mut c = load(
            "A = (0, 0)\nB = (4, 0)\nC = (5, 3)\nD = (2, 5)\nE = (-1, 3)\n\
             q = Polygon(A, B, C, D, E)\nV_1 = (9, 9)\nn = 4\n",
        )
        .unwrap();
        assert!(!c.lists.is_empty());
        let before = snapshot(&c);
        for line in [
            "A = Area(A, B, C, D, E)",
            "q = Polygon(A, B, C)",
            "q = Polygon(A, B, n)",
            "n = Vertex(q)",
            "V_1 = InteriorAngles(q)",
            "A = Angle(q)",
            "w = Polygon(A, B, 2000)",
        ] {
            assert!(exec(&mut c, line).is_err(), "{line}");
            assert_eq!(snapshot(&c), before, "{line}");
        }
        // `V_1` is taken, so the vertices are `V_{2}`, ...
        exec(&mut c, "V = Vertex(q)").unwrap();
        assert_eq!(c.label(Id(c.len() - 5)), "V_{2}");
    }
}
