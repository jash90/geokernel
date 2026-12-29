//! What each tool picks, when it is complete, the lines it runs and its hint.

use super::{NumberRequest, Pick, Tool};
use crate::labels::{next_greek, next_label, polygon_label, primed};
use crate::text::{self, Hint, Label};
use geo_kernel::kernel::Kind;

fn point(k: Option<Kind>) -> bool {
    matches!(k, None | Some(Kind::Point))
}

fn existing_point(k: Option<Kind>) -> bool {
    k == Some(Kind::Point)
}

/// A line or a segment (the kernel takes both wherever a line is expected).
pub(super) fn line_like(k: Option<Kind>) -> bool {
    matches!(k, Some(Kind::Line | Kind::Segment))
}

fn circle(k: Option<Kind>) -> bool {
    k == Some(Kind::Circle)
}

/// A circle, another conic or a part of one (`addSelectedConic`).
fn conic(k: Option<Kind>) -> bool {
    k.is_some_and(|kind| cut_of(kind) == Some(Cut::Conic))
}

/// The direction of a parallel or perpendicular line: a line, a segment or
/// a vector (`addSelectedVector`, `addSelectedLine`).
fn direction(k: Option<Kind>) -> bool {
    line_like(k) || k == Some(Kind::Vector)
}

/// What the tangent tool takes besides its point or line: a conic, a
/// function, a curve or an implicit curve (`tangents`).
fn tangent_curve(k: Option<Kind>) -> bool {
    matches!(k, Some(Kind::Function | Kind::Curve | Kind::ImplicitCurve))
}

/// What the inversion takes (`mirrorAtCircle`: the transformable objects
/// but images).
fn invertible(k: Option<Kind>) -> bool {
    k != Some(Kind::Image) && transformable(k)
}

/// What the reflections, rotations, dilations and translations accept
/// (`TestGeo.TRANSFORMABLE`, `addSelectedPolygon`), as far as the kernel
/// transforms it.
fn transformable(k: Option<Kind>) -> bool {
    matches!(
        k,
        Some(
            Kind::Point
                | Kind::Line
                | Kind::Segment
                | Kind::Ray
                | Kind::Vector
                | Kind::Circle
                | Kind::Conic
                | Kind::Arc
                | Kind::Sector
                | Kind::PolyLine
                | Kind::Polygon
                | Kind::Function
                | Kind::Curve
                | Kind::Image
                | Kind::ImplicitCurve
        )
    )
}

/// What the intersect tool takes, in the order it selects them from the
/// objects under one click (`EuclidianController.intersect`: lines, conics,
/// functions, implicit curves, polygons, polylines, curves).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Cut {
    Linear,
    Conic,
    Function,
    Implicit,
    Polygon,
    Polyline,
    Curve,
}

pub(crate) fn cut_of(kind: Kind) -> Option<Cut> {
    Some(match kind {
        Kind::Line | Kind::Segment | Kind::Ray => Cut::Linear,
        Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector => Cut::Conic,
        Kind::Function => Cut::Function,
        Kind::ImplicitCurve => Cut::Implicit,
        Kind::Polygon => Cut::Polygon,
        Kind::PolyLine => Cut::Polyline,
        Kind::Curve => Cut::Curve,
        _ => return None,
    })
}

/// Which object of a pair the intersect tool's command names first: the
/// argument order of the `AlgoDispatcher` call of each branch of
/// `EuclidianController.intersect` (an implicit curve, then a function,
/// then a line, then a conic); a pair of one class keeps the click order.
pub(crate) fn cut_arg_rank(kind: Kind) -> u8 {
    match cut_of(kind) {
        Some(Cut::Implicit) => 0,
        Some(Cut::Function) => 1,
        Some(Cut::Linear) => 2,
        Some(Cut::Conic) => 3,
        _ => 4,
    }
}

/// The branches of `EuclidianController.intersect`, in their order.
const CUT_PAIRS: [(Cut, Cut); 20] = [
    (Cut::Linear, Cut::Linear),
    (Cut::Conic, Cut::Conic),
    (Cut::Function, Cut::Function),
    (Cut::Linear, Cut::Conic),
    (Cut::Linear, Cut::Polyline),
    (Cut::Linear, Cut::Curve),
    (Cut::Curve, Cut::Curve),
    (Cut::Linear, Cut::Polygon),
    (Cut::Polyline, Cut::Polyline),
    (Cut::Polygon, Cut::Polygon),
    (Cut::Linear, Cut::Function),
    (Cut::Function, Cut::Polyline),
    (Cut::Function, Cut::Polygon),
    (Cut::Function, Cut::Conic),
    (Cut::Implicit, Cut::Function),
    (Cut::Implicit, Cut::Linear),
    (Cut::Implicit, Cut::Conic),
    (Cut::Implicit, Cut::Implicit),
    (Cut::Implicit, Cut::Polyline),
    (Cut::Implicit, Cut::Polygon),
];

/// The places of the two of `kinds` that the intersect tool intersects.
pub(crate) fn cut_pair(kinds: &[Kind]) -> Option<(usize, usize)> {
    CUT_PAIRS.iter().find_map(|&(a, b)| {
        let nth = |cut, n| {
            let mut places = (0..kinds.len()).filter(|&i| cut_of(kinds[i]) == Some(cut));
            places.nth(n)
        };
        let (a, b) = (nth(a, 0)?, nth(b, usize::from(a == b))?);
        Some((a.min(b), a.max(b)))
    })
}

/// Whether the intersect tool intersects `a` with `b`.
pub(crate) fn cuts(a: Kind, b: Kind) -> bool {
    cut_pair(&[a, b]).is_some()
}

/// Whether a click on a crossing of `a` and `b` makes the one point nearest
/// the pointer (`singlePointWanted`, the pairs with an `...Single` algorithm);
/// the other pairs make every point.
pub(crate) fn cuts_single(a: Kind, b: Kind) -> bool {
    use Cut::*;
    let (Some(a), Some(b)) = (cut_of(a), cut_of(b)) else {
        return false;
    };
    let (a, b) = (a.min(b), a.max(b));
    matches!(
        (a, b),
        (Linear | Conic, Conic | Function | Implicit)
            | (Function, Function | Implicit)
            | (Implicit, Implicit)
            | (Curve, Curve)
    )
}

/// Whether `cand` (`None`: a new point on empty space) may be the next pick
/// after `picks`.
pub(super) fn accepts(tool: Tool, picks: &[Kind], cand: Option<Kind>) -> bool {
    let n = picks.len();
    let first = picks.first().copied();
    let has = |f: fn(Option<Kind>) -> bool| picks.iter().any(|&k| f(Some(k)));
    match tool {
        Tool::Point | Tool::PointOnObject | Tool::ComplexNumber => {
            n == 0 && cand.is_none_or(|kind| kind == Kind::Point)
        }
        Tool::Relation => n < 2 && cand.is_some(),
        Tool::SegmentFixed => n == 0 && point(cand),
        // a segment without point objects at its ends is taken whole
        Tool::AngleFixed => {
            (n < 2 && point(cand) && first != Some(Kind::Segment))
                || (n == 0 && cand == Some(Kind::Segment))
        }
        Tool::Extremum => {
            n == 0 && matches!(cand, Some(Kind::Function | Kind::Conic | Kind::Circle))
        }
        Tool::Roots => {
            let line = matches!(cand, Some(Kind::Line | Kind::Segment | Kind::Ray));
            n == 0 && (line || conic(cand) || cand == Some(Kind::Function))
        }
        Tool::RigidPolygon => {
            (n < super::MAX_RIGID_VERTICES && point(cand))
                || (n == 0 && cand == Some(Kind::Polygon))
        }
        Tool::AttachDetach => false,
        Tool::Intersect => match (first, cand) {
            (None, Some(kind)) => cut_of(kind).is_some(),
            (Some(a), Some(b)) => n == 1 && cuts(a, b),
            _ => false,
        },
        Tool::Midpoint => match n {
            0 => point(cand) || conic(cand) || matches!(cand, Some(Kind::Segment | Kind::Polygon)),
            1 => point(cand),
            _ => false,
        },
        Tool::Line | Tool::Segment | Tool::Ray | Tool::Vector | Tool::Circle | Tool::Semicircle => {
            n < 2 && point(cand)
        }
        Tool::Bisector => match n {
            0 => point(cand) || cand == Some(Kind::Segment),
            1 => point(cand),
            _ => false,
        },
        Tool::Circle3
        | Tool::CircularArc
        | Tool::CircumcircularArc
        | Tool::CircularSector
        | Tool::CircumcircularSector
        | Tool::Ellipse
        | Tool::Hyperbola => n < 3 && point(cand),
        Tool::Conic5 => n < 5 && point(cand),
        // Clicking the first vertex again is handled by the tool state.
        Tool::Polygon => point(cand),
        Tool::Polyline => n < 500 && point(cand),
        Tool::VectorPolygon => (n < 1000 && point(cand)) || cand == Some(Kind::Polygon),
        Tool::Compasses => match picks {
            [] | [Kind::Point] => point(cand) || matches!(cand, Some(Kind::Segment | Kind::Circle)),
            [Kind::Segment | Kind::Circle]
            | [Kind::Point, Kind::Point | Kind::Segment | Kind::Circle] => point(cand),
            _ => false,
        },
        Tool::Parabola => match first {
            None => point(cand) || matches!(cand, Some(Kind::Line | Kind::Segment | Kind::Ray)),
            Some(Kind::Point) => {
                n == 1 && matches!(cand, Some(Kind::Line | Kind::Segment | Kind::Ray))
            }
            Some(_) => n == 1 && point(cand),
        },
        Tool::Area => {
            n == 0
                && matches!(
                    cand,
                    Some(Kind::Polygon | Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector)
                )
        }
        Tool::Locus => match picks {
            [] | [Kind::Point] => matches!(cand, Some(Kind::Point | Kind::Number)),
            [Kind::Number] => cand == Some(Kind::Point),
            _ => false,
        },
        Tool::Slope => {
            n == 0
                && matches!(
                    cand,
                    Some(Kind::Line | Kind::Segment | Kind::Ray | Kind::Function)
                )
        }
        Tool::VectorFromPoint => match first {
            None => matches!(cand, Some(Kind::Point | Kind::Vector)),
            Some(Kind::Point) => n == 1 && cand == Some(Kind::Vector),
            Some(_) => n == 1 && existing_point(cand),
        },
        Tool::RegularPolygon => n < 2 && point(cand),
        Tool::CircleRadius => n == 0 && point(cand),
        // A function is a direction too, its slope when it is linear, and is
        // picked beside a line or a vector (`addSelectedFunction` in
        // `parallel` and `orthogonal`).
        Tool::Perpendicular | Tool::Parallel => {
            let function = |k: Option<Kind>| k == Some(Kind::Function);
            (point(cand) && !has(point))
                || (direction(cand) && !has(direction))
                || (function(cand) && !has(function))
        }
        Tool::AngleBisector => match first {
            None => point(cand) || line_like(cand),
            Some(Kind::Point) => n < 3 && point(cand),
            Some(_) => n < 2 && line_like(cand),
        },
        // Two conics, or a conic and a point or a line; a function, a curve
        // or an implicit curve with a point. Each is in a list of its own.
        Tool::Tangents => {
            let pole = |k: Option<Kind>| existing_point(k) || line_like(k);
            conic(cand)
                || (tangent_curve(cand) && !has(tangent_curve))
                || (pole(cand) && !picks.iter().any(|&k| pole(Some(k))))
        }
        // A list of points is taken at any time; a second point finishes
        // (`fitLine`: `addSelectedList(hits, 1, ..)` runs before the points).
        // A click on empty space makes no point.
        Tool::FitLine => n <= 1 && (existing_point(cand) || cand == Some(Kind::List)),
        // A point (polar) or a line (diameter) with a conic, or a vector,
        // which gives way to the point or line picked with it.
        Tool::Polar => {
            let pole = |k: Option<Kind>| existing_point(k) || line_like(k);
            let vector = |k: Option<Kind>| k == Some(Kind::Vector);
            [conic, pole, vector].iter().any(|&f| f(cand) && !has(f))
        }
        // Lines or vectors, not both. One stays picked beside the points,
        // but counts no more.
        Tool::Angle => {
            let linear = |k| matches!(k, Some(Kind::Line | Kind::Segment | Kind::Ray));
            let vector = |k| k == Some(Kind::Vector);
            point(cand)
                || (linear(cand) && !has(point) && !has(vector))
                || (vector(cand) && !has(point) && !has(linear))
                || (n == 0 && cand == Some(Kind::Polygon))
        }
        Tool::Distance => match first {
            None => {
                existing_point(cand)
                    || line_like(cand)
                    || circle(cand)
                    || cand == Some(Kind::Polygon)
            }
            Some(Kind::Point) => n == 1 && (existing_point(cand) || line_like(cand)),
            Some(Kind::Line) => n == 1 && (existing_point(cand) || cand == Some(Kind::Line)),
            Some(_) => false,
        },
        // A click on empty space makes the point to reflect or rotate, or
        // the mirror or the centre (`createNewPoint` for these modes). A line
        // picked first is the mirror (`mirrorAtLine`), a point picked first
        // before an object that is not a point is the centre
        // (`rotateByAngle`).
        Tool::ReflectLine => match first {
            None => transformable(cand) || cand.is_none(),
            Some(k) if line_like(Some(k)) => n == 1 && (transformable(cand) || cand.is_none()),
            Some(_) => n == 1 && line_like(cand),
        },
        Tool::ReflectPoint => match n {
            0 => transformable(cand) || cand.is_none(),
            1 => point(cand),
            _ => false,
        },
        Tool::Rotate => match first {
            None => transformable(cand) || cand.is_none(),
            Some(Kind::Point) => n == 1 && (point(cand) || transformable(cand)),
            Some(_) => n == 1 && point(cand),
        },
        Tool::Dilate => match n {
            0 => transformable(cand) || cand.is_none(),
            1 => point(cand),
            _ => false,
        },
        Tool::ReflectCircle => match n {
            0 => invertible(cand) || cand.is_none(),
            1 => circle(cand),
            _ => false,
        },
        // A vector, or two points that make one (`translateByVector`). A
        // click on empty space makes a point each time.
        Tool::Translate => match picks {
            [] => transformable(cand) || matches!(cand, None | Some(Kind::List)),
            [_] => point(cand) || cand == Some(Kind::Vector),
            [_, Kind::Point] => point(cand),
            _ => false,
        },
        Tool::Move
        | Tool::Slider
        | Tool::Checkbox
        | Tool::InputBox
        | Tool::Button
        | Tool::CreateList
        | Tool::Text
        | Tool::PenStroke
        | Tool::FreehandShape
        | Tool::FreehandFunction
        | Tool::FunctionInspector
        | Tool::Custom(_)
        | Tool::Image
        | Tool::MoveRotate
        | Tool::ShowHideLabel
        | Tool::CopyVisualStyle
        | Tool::MoveView
        | Tool::ZoomIn
        | Tool::ZoomOut
        | Tool::ShowHide
        | Tool::Delete => false,
    }
}

/// How a complete set of picks finishes.
pub(super) enum Finish {
    Now,
    Ask(NumberRequest),
}

/// `Some` once `picks` complete the tool.
pub(super) fn finish(tool: Tool, picks: &[Kind]) -> Option<Finish> {
    let n = picks.len();
    let first = picks.first().copied();
    let last = picks.last().copied();
    let done = match tool {
        Tool::Point | Tool::PointOnObject | Tool::ComplexNumber | Tool::Roots | Tool::Extremum => {
            n == 1
        }
        Tool::SegmentFixed => {
            return (n == 1).then_some(Finish::Ask(NumberRequest {
                title: text::tool_caption(tool),
                prompt: text::label(Label::Length),
                default: 2.0,
                degrees: false,
            }))
        }
        Tool::AngleFixed => {
            return (n == 2 || first == Some(Kind::Segment)).then_some(Finish::Ask(NumberRequest {
                title: text::tool_caption(tool),
                prompt: text::label(Label::AngleInDegrees),
                default: 45.0,
                degrees: true,
            }))
        }
        Tool::Midpoint | Tool::Bisector => n == 2 || (n == 1 && first != Some(Kind::Point)),
        Tool::Distance => {
            n == 2
                || (n == 1 && matches!(first, Some(Kind::Segment | Kind::Circle | Kind::Polygon)))
        }
        Tool::Circle3
        | Tool::CircularArc
        | Tool::CircumcircularArc
        | Tool::CircularSector
        | Tool::CircumcircularSector
        | Tool::Ellipse
        | Tool::Hyperbola => n == 3,
        Tool::Conic5 => n == 5,
        Tool::Area | Tool::Slope => n == 1,
        Tool::Locus => n == 2,
        Tool::Compasses => matches!(
            picks,
            [Kind::Segment | Kind::Circle, Kind::Point] | [Kind::Point, _, Kind::Point]
        ),
        Tool::Angle => {
            let points = picks.iter().filter(|&&k| k == Kind::Point).count();
            points == 3 || picks.contains(&Kind::Polygon) || (points == 0 && n == 2)
        }
        Tool::Tangents => {
            let conics = picks.iter().filter(|&&k| conic(Some(k))).count();
            let curves = picks.iter().filter(|&&k| tangent_curve(Some(k))).count();
            let poles = n - conics - curves;
            conics == 2 || conics + poles == 2 || (curves == 1 && picks.contains(&Kind::Point))
        }
        Tool::AngleBisector => n == 3 || (n == 2 && first != Some(Kind::Point)),
        // The line is made as soon as a second point is picked
        // (`selPoints() > 1`); a selection rectangle can bring more.
        Tool::FitLine => n >= 2 || last == Some(Kind::List),
        Tool::CircleRadius => {
            return (n == 1).then_some(Finish::Ask(NumberRequest {
                title: text::tool_caption(Tool::CircleRadius),
                prompt: text::label(Label::Radius),
                default: 2.0,
                degrees: false,
            }))
        }
        Tool::Polygon | Tool::Polyline | Tool::RigidPolygon => false,
        Tool::VectorPolygon => picks == [Kind::Polygon],
        Tool::RegularPolygon => {
            return (n == 2).then_some(Finish::Ask(NumberRequest {
                title: text::tool_caption(Tool::RegularPolygon),
                prompt: text::label(Label::VertexCount),
                default: 4.0,
                degrees: false,
            }))
        }
        Tool::Translate => n == 3 || (n == 2 && last == Some(Kind::Vector)),
        Tool::Rotate => {
            return (n == 2).then_some(Finish::Ask(NumberRequest {
                title: text::tool_caption(Tool::Rotate),
                prompt: text::label(Label::AngleInDegrees),
                default: 45.0,
                degrees: true,
            }))
        }
        Tool::Dilate => {
            return (n == 2).then_some(Finish::Ask(NumberRequest {
                title: text::tool_caption(Tool::Dilate),
                prompt: text::label(Label::Scale),
                default: 2.0,
                degrees: false,
            }))
        }
        Tool::Polar => n > 1 && picks.iter().any(|&k| conic(Some(k))),
        Tool::Perpendicular | Tool::Parallel => n > 1 && picks.contains(&Kind::Point),
        _ => n == 2,
    };
    done.then_some(Finish::Now)
}

/// Whether the tool leaves `pick` where `picks` make a result: it has a list
/// of each kind and empties those that the result reads
/// (`getSelectedPointsND` and its siblings).
pub(super) fn is_spare(tool: Tool, picks: &[Kind], pick: Kind) -> bool {
    match tool {
        // `parallel` takes the line or the vector
        Tool::Parallel | Tool::Perpendicular => picks.len() > 2 && pick == Kind::Function,
        Tool::Angle => picks.contains(&Kind::Point) && pick != Kind::Point,
        Tool::Tangents => tangent_curve(Some(pick)) && picks.iter().any(|&kind| conic(Some(kind))),
        _ => false,
    }
}

/// The script lines for complete `picks`: new free points first, then the
/// result. `number` is the number the tool asked for, in the kernel's unit,
/// and `literal` the same number as the command takes it: the dialog's
/// number is unnamed (`DialogManager` suppresses its label).
pub(super) fn build(
    tool: Tool,
    picks: &[Pick],
    number: Option<f64>,
    literal: Option<&str>,
    is_taken: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut allocated: Vec<String> = Vec::new();
    let taken = |l: &str, allocated: &[String]| is_taken(l) || allocated.iter().any(|a| a == l);
    let kinds: Vec<Kind> = picks.iter().map(Pick::kind).collect();
    let args: Vec<String> = picks.iter().map(|p| p.label().to_owned()).collect();
    let num = literal.unwrap_or("");
    let a = |i: usize| args[i].as_str();
    // The point (or line, or vector) first, the conic or curve second.
    let curve_last = || {
        let pole = |k: Kind| matches!(k, Kind::Point | Kind::Line | Kind::Segment | Kind::Vector);
        if !pole(kinds[0]) && pole(kinds[1]) {
            format!("{}, {}", a(1), a(0))
        } else {
            format!("{}, {}", a(0), a(1))
        }
    };
    // Perpendicular and parallel take the point first, then the line.
    let point_first = || {
        if kinds[0] == Kind::Point {
            format!("{}, {}", a(0), a(1))
        } else {
            format!("{}, {}", a(1), a(0))
        }
    };
    enum Name {
        Fresh(Kind),
        /// `t1`, `q1`, ... by the number of vertices.
        Polygon(usize),
        Greek,
        /// The label of the pick at this place, primed.
        PrimeOf(usize),
        Slope,
        Area,
    }
    let construct = |command: &str, args: &[String], kind: Kind| {
        (format!("{command}({})", args.join(", ")), Name::Fresh(kind))
    };
    let (rhs, name) = match tool {
        Tool::Point
        | Tool::PointOnObject
        | Tool::ComplexNumber
        | Tool::Relation
        | Tool::AttachDetach
        | Tool::VectorPolygon => return lines,
        Tool::SegmentFixed => (
            format!("Segment({}, {})", a(0), number.expect("length")),
            Name::Fresh(Kind::Segment),
        ),
        // `createAngle(segment.getEndPoint(), segment.getStartPoint())`:
        // the rotated point of an unnamed end takes a default name
        Tool::AngleFixed if kinds[0] == Kind::Segment => {
            let angle = next_greek(is_taken);
            let point = next_label(Kind::Point, |l| is_taken(l) || l == angle);
            let radians = number.expect("angle");
            lines.push(format!(
                "{{{angle}, {point}}} = Angle(Point({0}, 1), Point({0}, 0), {radians})",
                a(0)
            ));
            return lines;
        }
        Tool::AngleFixed => {
            let angle = next_greek(is_taken);
            let point = primed(a(0), Kind::Point, is_taken);
            let radians = number.expect("angle");
            lines.push(format!(
                "{{{angle}, {point}}} = Angle({}, {}, {radians})",
                a(0),
                a(1)
            ));
            return lines;
        }
        Tool::RigidPolygon => (
            format!("RigidPolygon({})", args.join(", ")),
            Name::Polygon(args.len()),
        ),
        Tool::Extremum if kinds[0] != Kind::Function => construct("Vertex", &args, Kind::Point),
        Tool::Extremum => construct("Extremum", &args, Kind::Point),
        Tool::Roots if matches!(kinds[0], Kind::Function | Kind::Segment | Kind::Ray) => {
            construct("Root", &args, Kind::Point)
        }
        Tool::Roots => (
            format!("Intersect(xAxis, {})", a(0)),
            Name::Fresh(Kind::Point),
        ),
        Tool::Locus => (
            format!("Locus({})", point_first()),
            Name::Fresh(Kind::Locus),
        ),
        Tool::Intersect
            if kinds.contains(&Kind::Conic)
                && kinds.iter().any(|&k| cut_of(k) == Some(Cut::Linear)) =>
        {
            let (line, conic) = if kinds[0] != Kind::Conic {
                (a(0), a(1))
            } else {
                (a(1), a(0))
            };
            for index in [1, 2] {
                let label = next_label(Kind::Point, |l| taken(l, &allocated));
                lines.push(format!("{label} = Intersect({line}, {conic}, {index})"));
                allocated.push(label);
            }
            return lines;
        }
        Tool::Intersect => {
            let (first, second) = if cut_arg_rank(kinds[1]) < cut_arg_rank(kinds[0]) {
                (a(1), a(0))
            } else {
                (a(0), a(1))
            };
            (
                format!("Intersect({first}, {second})"),
                Name::Fresh(Kind::Point),
            )
        }
        Tool::Midpoint if conic(Some(kinds[0])) => {
            (format!("Center({})", a(0)), Name::Fresh(Kind::Point))
        }
        Tool::Midpoint if kinds[0] == Kind::Polygon => {
            (format!("Centroid({})", a(0)), Name::Fresh(Kind::Point))
        }
        Tool::Midpoint => (
            format!("Midpoint({})", args.join(", ")),
            Name::Fresh(Kind::Point),
        ),
        Tool::Line => (format!("Line({}, {})", a(0), a(1)), Name::Fresh(Kind::Line)),
        Tool::Segment => (
            format!("Segment({}, {})", a(0), a(1)),
            Name::Fresh(Kind::Segment),
        ),
        Tool::Ray => (format!("Ray({}, {})", a(0), a(1)), Name::Fresh(Kind::Ray)),
        Tool::Vector => (
            format!("Vector({}, {})", a(0), a(1)),
            Name::Fresh(Kind::Vector),
        ),
        Tool::Circle => (
            format!("Circle({}, {})", a(0), a(1)),
            Name::Fresh(Kind::Circle),
        ),
        Tool::Circle3 => (
            format!("Circle({})", args.join(", ")),
            Name::Fresh(Kind::Circle),
        ),
        Tool::Semicircle => construct("Semicircle", &args, Kind::Arc),
        Tool::CircularArc => construct("CircularArc", &args, Kind::Arc),
        Tool::CircumcircularArc => construct("CircumcircularArc", &args, Kind::Arc),
        Tool::CircularSector => construct("CircularSector", &args, Kind::Sector),
        Tool::CircumcircularSector => construct("CircumcircularSector", &args, Kind::Sector),
        Tool::Ellipse => construct("Ellipse", &args, Kind::Conic),
        Tool::Hyperbola => construct("Hyperbola", &args, Kind::Conic),
        Tool::Conic5 => construct("Conic", &args, Kind::Conic),
        Tool::Parabola => (
            format!("Parabola({})", point_first()),
            Name::Fresh(Kind::Conic),
        ),
        Tool::Polyline => construct("PolyLine", &args, Kind::PolyLine),
        Tool::Area => (format!("Area({})", a(0)), Name::Area),
        Tool::Slope => (format!("Slope({})", a(0)), Name::Slope),
        Tool::Compasses => {
            let center = a(args.len() - 1);
            let radius = match kinds.as_slice() {
                [Kind::Segment, _] => args[0].clone(),
                [Kind::Point, Kind::Segment, _] => args[1].clone(),
                [Kind::Circle, _] => format!("Radius({})", a(0)),
                [Kind::Point, Kind::Circle, _] => format!("Radius({})", a(1)),
                _ => format!("Segment({}, {})", a(0), a(1)),
            };
            (
                format!("Circle({center}, {radius})"),
                Name::Fresh(Kind::Circle),
            )
        }
        Tool::VectorFromPoint => {
            let (point, vector) = if kinds[0] == Kind::Point {
                (a(0), a(1))
            } else {
                (a(1), a(0))
            };
            let endpoint = primed(point, Kind::Point, |l| taken(l, &allocated));
            lines.push(format!("{endpoint} = Translate({point}, {vector})"));
            allocated.push(endpoint.clone());
            (
                format!("Vector({point}, {endpoint})"),
                Name::Fresh(Kind::Vector),
            )
        }
        Tool::CircleRadius => (
            format!("Circle({}, {num})", a(0)),
            Name::Fresh(Kind::Circle),
        ),
        // Through a point along a vector (`AlgoLinePointVector`) or across
        // it (`AlgoOrthoLinePointVector`).
        Tool::Perpendicular if kinds.contains(&Kind::Vector) => (
            format!("PerpendicularLine({})", point_first()),
            Name::Fresh(Kind::Line),
        ),
        Tool::Parallel if kinds.contains(&Kind::Vector) => {
            (format!("Line({})", point_first()), Name::Fresh(Kind::Line))
        }
        Tool::Perpendicular => (
            format!("Perpendicular({})", point_first()),
            Name::Fresh(Kind::Line),
        ),
        Tool::Parallel => (
            format!("Parallel({})", point_first()),
            Name::Fresh(Kind::Line),
        ),
        Tool::Bisector => (
            format!("PerpendicularBisector({})", args.join(", ")),
            Name::Fresh(Kind::Line),
        ),
        Tool::AngleBisector => (
            format!("AngleBisector({})", args.join(", ")),
            Name::Fresh(Kind::Line),
        ),
        // The point or line first, the curve second; two conics as picked.
        Tool::Tangents => (
            format!("Tangent({})", curve_last()),
            Name::Fresh(Kind::Line),
        ),
        Tool::Polar => {
            let of = |f: fn(Kind) -> bool| kinds.iter().position(|&k| f(k));
            let conic = of(|k| conic(Some(k))).expect("a conic");
            let pole = of(|k| k == Kind::Point || line_like(Some(k)))
                .or_else(|| of(|k| k == Kind::Vector))
                .expect("a pole or a direction");
            let command = if kinds[pole] == Kind::Point {
                "Polar"
            } else {
                "Diameter"
            };
            (
                format!("{command}({}, {})", a(pole), a(conic)),
                Name::Fresh(Kind::Line),
            )
        }
        // A list is the line's input as it is; the points go into a list of
        // their own, which stays unnamed (`fitLine`: `wrapInList`).
        Tool::FitLine => {
            let list = match picks.iter().find(|p| p.kind() == Kind::List) {
                Some(list) => list.label().to_owned(),
                None => format!("{{{}}}", args.join(", ")),
            };
            (format!("FitLine({list})"), Name::Fresh(Kind::Line))
        }
        Tool::Polygon => (
            format!("Polygon({})", args.join(", ")),
            Name::Polygon(args.len()),
        ),
        Tool::RegularPolygon => (
            format!("Polygon({}, {}, {num})", a(0), a(1)),
            Name::Polygon(number.map_or(0, |n| n.round().max(0.0) as usize)),
        ),
        Tool::Angle if kinds[0] == Kind::Polygon => {
            (format!("InteriorAngles({})", a(0)), Name::Greek)
        }
        Tool::Angle => (format!("Angle({})", args.join(", ")), Name::Greek),
        // Two points, or a point and a line, make a text
        // (`createDistanceText`).
        Tool::Distance
            if kinds.len() == 2
                && kinds.contains(&Kind::Point)
                && kinds
                    .iter()
                    .all(|&k| k == Kind::Point || line_like(Some(k)) || k == Kind::Ray) =>
        {
            let (point, other) = if kinds[0] == Kind::Point {
                (a(0), a(1))
            } else {
                (a(1), a(0))
            };
            let is_point = kinds == [Kind::Point, Kind::Point];
            match super::measure::distance_text(point, other, is_point, &|l| taken(l, &allocated)) {
                Some(text) => lines.extend(text),
                None => lines.clear(),
            }
            return lines;
        }
        Tool::Distance => match kinds.as_slice() {
            [Kind::Segment] => (format!("Length({})", a(0)), Name::Fresh(Kind::Number)),
            [Kind::Circle] => (
                format!("Circumference({})", a(0)),
                Name::Fresh(Kind::Number),
            ),
            [Kind::Polygon] => (format!("Perimeter({})", a(0)), Name::Fresh(Kind::Number)),
            _ => (
                format!("Distance({}, {})", a(0), a(1)),
                Name::Fresh(Kind::Number),
            ),
        },
        Tool::ReflectLine if line_like(Some(kinds[0])) && !line_like(Some(kinds[1])) => {
            (format!("Reflect({}, {})", a(1), a(0)), Name::PrimeOf(1))
        }
        Tool::ReflectCircle if kinds[0] == Kind::Vector => (
            format!("$invertVector({}, {})", a(0), a(1)),
            Name::PrimeOf(0),
        ),
        Tool::ReflectLine | Tool::ReflectPoint | Tool::ReflectCircle => {
            (format!("Reflect({}, {})", a(0), a(1)), Name::PrimeOf(0))
        }
        Tool::Rotate if kinds[1] != Kind::Point => (
            format!("Rotate({}, {num}, {})", a(1), a(0)),
            Name::PrimeOf(1),
        ),
        Tool::Rotate => (
            format!("Rotate({}, {num}, {})", a(0), a(1)),
            Name::PrimeOf(0),
        ),
        Tool::Dilate => (
            format!("Dilate({}, {num}, {})", a(0), a(1)),
            Name::PrimeOf(0),
        ),
        // The vector of two points takes a default label
        // (`vectorND(null, ..)` labels its output), as the recording
        // `tool_translate_polygon_by_two_points` shows.
        Tool::Translate if args.len() == 3 => {
            let vector = next_label(Kind::Vector, |l| taken(l, &allocated));
            lines.push(format!("{vector} = Vector({}, {})", a(1), a(2)));
            allocated.push(vector.clone());
            (format!("Translate({}, {vector})", a(0)), Name::PrimeOf(0))
        }
        Tool::Translate => (format!("Translate({}, {})", a(0), a(1)), Name::PrimeOf(0)),
        Tool::Move
        | Tool::Slider
        | Tool::Checkbox
        | Tool::InputBox
        | Tool::Button
        | Tool::CreateList
        | Tool::Text
        | Tool::PenStroke
        | Tool::FreehandShape
        | Tool::FreehandFunction
        | Tool::FunctionInspector
        | Tool::Custom(_)
        | Tool::Image
        | Tool::MoveRotate
        | Tool::ShowHideLabel
        | Tool::CopyVisualStyle
        | Tool::MoveView
        | Tool::ZoomIn
        | Tool::ZoomOut
        | Tool::ShowHide
        | Tool::Delete => return lines,
    };
    let label = match name {
        Name::Fresh(kind) => next_label(kind, |l| taken(l, &allocated)),
        Name::Greek => next_greek(|l| taken(l, &allocated)),
        Name::Polygon(n) => polygon_label(n, |l| taken(l, &allocated)),
        Name::PrimeOf(i) => primed(a(i), kinds[i], |l| taken(l, &allocated)),
        Name::Slope => numbered_name("m".to_owned(), |l| taken(l, &allocated)),
        Name::Area => numbered_name(format!("area{}", a(0).replace(['_', '{', '}'], "")), |l| {
            taken(l, &allocated)
        }),
    };
    lines.push(format!("{label} = {rhs}"));
    if tool == Tool::Slope {
        // `createSlopeText` shows the slope's value
        lines.push(super::measure::label_mode(&label, 1));
    }
    lines
}

fn numbered_name(base: String, is_taken: impl Fn(&str) -> bool) -> String {
    if !is_taken(&base) {
        return base;
    }
    (1..)
        .map(|i| {
            if i < 10 {
                format!("{base}_{i}")
            } else {
                format!("{base}_{{{i}}}")
            }
        })
        .find(|l| !is_taken(l))
        .unwrap()
}

/// What the next click should be (the text is in `crate::text`).
pub(super) fn hint(tool: Tool, picks: &[Kind]) -> Hint {
    let n = picks.len();
    let first = picks.first().copied();
    match (tool, n) {
        (Tool::Move, _) => Hint::DragPoint,
        (Tool::Point | Tool::PointOnObject | Tool::ComplexNumber, _) => Hint::ClickToPlacePoint,
        (Tool::Relation, 0) => Hint::FirstObject,
        (Tool::Relation, _) => Hint::SecondObject,
        (Tool::SegmentFixed, _) => Hint::FirstEndOfSegment,
        (Tool::AngleFixed, 0) => Hint::TwoPointsOrSegment,
        (Tool::AngleFixed, _) => Hint::VertexOfAngle,
        (Tool::RigidPolygon, 0) => Hint::VectorPolygonStart,
        (Tool::RigidPolygon, 1 | 2) => Hint::NextVertex,
        (Tool::RigidPolygon, _) => Hint::NextVertexOrClose,
        (Tool::Extremum, _) => Hint::ExtremumObject,
        (Tool::Roots, _) => Hint::RootsObject,
        (Tool::AttachDetach, _) => Hint::Attachment,

        (Tool::Intersect, 0) => Hint::FirstObject,
        (Tool::Intersect, _) => Hint::SecondObject,
        (Tool::Midpoint, 0) => Hint::MidpointObjects,
        (Tool::Midpoint, _) => Hint::SecondPoint,
        (Tool::Line, 0) => Hint::FirstPointOfLine,
        (Tool::Line, _) => Hint::SecondPointOfLine,
        (Tool::Segment, 0) => Hint::FirstEndOfSegment,
        (Tool::Segment, _) => Hint::SecondEndOfSegment,
        (Tool::Ray, 0) => Hint::StartOfRay,
        (Tool::Ray, _) => Hint::PointOnRay,
        (Tool::Vector, 0) => Hint::StartOfVector,
        (Tool::Vector, _) => Hint::EndOfVector,
        (Tool::Perpendicular | Tool::Parallel, 0) => Hint::PointOrDirection,
        (Tool::Perpendicular | Tool::Parallel, _) if first == Some(Kind::Point) => {
            Hint::PointOrDirection
        }
        (Tool::Perpendicular | Tool::Parallel, _) => Hint::Point,
        (Tool::Bisector, 0) => Hint::TwoPointsOrSegment,
        (Tool::Bisector, _) => Hint::SecondPoint,
        (Tool::AngleBisector, 0) => Hint::ThreePointsOrTwoLines,
        (Tool::AngleBisector, _) if first == Some(Kind::Point) => Hint::NextPoint,
        (Tool::AngleBisector, _) => Hint::SecondLine,
        (Tool::Tangents, 0) => Hint::TangentObjects,
        (Tool::Tangents, _) if conic(first) => Hint::PointOrLine,
        (Tool::Tangents, _) if tangent_curve(first) => Hint::Point,
        (Tool::Tangents, _) if first == Some(Kind::Point) => Hint::TangentObjects,
        (Tool::Tangents, _) => Hint::Conic,
        (Tool::Polar, 0) => Hint::PolarObjects,
        (Tool::Polar, _) if conic(first) => Hint::PolarObjects,
        (Tool::Polar, _) => Hint::Conic,
        (Tool::FitLine, _) => Hint::FitLinePoints,
        (Tool::Circle, 0) => Hint::CenterOfCircle,
        (Tool::Circle, _) => Hint::PointOnCircle,
        (Tool::CircleRadius, _) => Hint::CenterOfCircle,
        (Tool::Circle3 | Tool::CircumcircularArc | Tool::CircumcircularSector, _) => {
            Hint::ThreePointsOfCircle
        }
        (Tool::Semicircle, 0) => Hint::Point,
        (Tool::Semicircle, _) => Hint::SecondPoint,
        (Tool::CircularArc | Tool::CircularSector, 0) => Hint::CenterOfCircle,
        (Tool::CircularArc | Tool::CircularSector, 1) => Hint::StartOfArc,
        (Tool::CircularArc | Tool::CircularSector, _) => Hint::EndOfArc,
        (Tool::Ellipse | Tool::Hyperbola, 0) => Hint::FirstFocus,
        (Tool::Ellipse | Tool::Hyperbola, 1) => Hint::SecondFocus,
        (Tool::Ellipse | Tool::Hyperbola, _) => Hint::PointOnConic,
        (Tool::Parabola, 0) => Hint::FocusOrDirectrix,
        (Tool::Parabola, _) if first == Some(Kind::Point) => Hint::Directrix,
        (Tool::Parabola, _) => Hint::Focus,
        (Tool::Conic5, 0) => Hint::FivePoints,
        (Tool::Conic5, _) => Hint::NextPoint,
        (Tool::Compasses, 0) => Hint::TwoPointsSegmentOrCircle,
        (Tool::Compasses, 1) if first == Some(Kind::Point) => Hint::TwoPointsSegmentOrCircle,
        (Tool::Compasses, _) => Hint::CenterOfCircle,
        (Tool::Polyline, 0) => Hint::FirstVertex,
        (Tool::Polyline, 1 | 2) => Hint::NextVertex,
        (Tool::Polyline, _) => Hint::NextVertexOrFinish,
        (Tool::VectorPolygon, 0) => Hint::VectorPolygonStart,
        (Tool::VectorPolygon, 1 | 2) => Hint::NextVertex,
        (Tool::VectorPolygon, _) => Hint::NextVertexOrClose,
        (Tool::Area, _) => Hint::AreaObject,
        (Tool::Slope, _) => Hint::SlopeObject,
        (Tool::CreateList, _) => Hint::SelectListMembers,
        (Tool::Locus, 0) => Hint::LocusPoint,
        (Tool::Locus, _) => Hint::LocusDriver,
        (Tool::PenStroke | Tool::FreehandShape | Tool::FreehandFunction, _) => Hint::DrawStroke,
        (Tool::Custom(_), _) => Hint::CustomInput,
        (Tool::FunctionInspector, _) => Hint::InspectFunction,
        (Tool::MoveRotate, _) => Hint::RotateByDragging,
        (Tool::Image, _) => Hint::PlaceImage,
        (Tool::ShowHideLabel, _) => Hint::ToggleLabel,
        (Tool::CopyVisualStyle, _) => Hint::CopyStyle,
        (Tool::VectorFromPoint, 0) => Hint::PointOrVector,
        (Tool::VectorFromPoint, _) if first == Some(Kind::Point) => Hint::Vector,
        (Tool::VectorFromPoint, _) => Hint::Point,
        (Tool::Polygon, 0) => Hint::FirstVertex,
        (Tool::Polygon, 1 | 2) => Hint::NextVertex,
        (Tool::Polygon, _) => Hint::NextVertexOrClose,
        (Tool::RegularPolygon, 0) => Hint::FirstVertex,
        (Tool::RegularPolygon, _) => Hint::SecondVertex,
        (Tool::Angle, 0) => Hint::AngleObjects,
        (Tool::Angle, _) if first == Some(Kind::Vector) => Hint::Vector,
        (Tool::Angle, _) if first != Some(Kind::Point) => Hint::SecondLine,
        (Tool::Angle, 1) => Hint::VertexOfAngle,
        (Tool::Angle, _) => Hint::PointOnSecondArm,
        (Tool::Distance, 0) => Hint::DistanceObjects,
        (Tool::Distance, _) if first == Some(Kind::Point) => Hint::PointOrLine,
        (Tool::Distance, _) => Hint::Point,
        (Tool::ReflectLine, 0)
        | (Tool::ReflectPoint, 0)
        | (Tool::Rotate, 0)
        | (Tool::Translate, 0)
        | (Tool::Dilate, 0) => Hint::ObjectToTransform,
        (Tool::ReflectLine, _) if line_like(first) => Hint::ObjectToTransform,
        (Tool::ReflectLine, _) => Hint::MirrorLine,
        (Tool::ReflectPoint, _) => Hint::MirrorPoint,
        (Tool::Rotate, _) if first == Some(Kind::Point) => Hint::CenterOrObjectToRotate,
        (Tool::Rotate, _) => Hint::CenterOfRotation,
        (Tool::Dilate, _) => Hint::CenterOfDilation,
        (Tool::Translate, 1) => Hint::VectorOrTwoPoints,
        (Tool::Translate, _) => Hint::EndOfVector,
        (Tool::ReflectCircle, 0) => Hint::ObjectToTransform,
        (Tool::ReflectCircle, _) => Hint::InversionCircle,
        (Tool::Slider | Tool::Checkbox | Tool::InputBox | Tool::Button | Tool::Text, _) => {
            Hint::PlaceControl
        }
        (Tool::MoveView, _) => Hint::DragView,
        (Tool::ZoomIn, _) => Hint::ClickToZoomIn,
        (Tool::ZoomOut, _) => Hint::ClickToZoomOut,
        (Tool::ShowHide, _) => Hint::ObjectToShowOrHide,
        (Tool::Delete, _) => Hint::ObjectToDelete,
    }
}
