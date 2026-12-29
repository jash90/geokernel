// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoAttachCopyToView.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdAttachCopyToView.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! `AttachCopyToView`: a copy of an object that keeps its place on the
//! screen of a graphics view. The matrix of the copy is a hidden list whose
//! cells follow the window of the view; the copy itself is what
//! `ApplyMatrix` makes of the object.

use super::measure::MeasureDef;
use super::point::PointDef;
use super::polygon::{count_arg, Count};
use super::vector::VectorDef;
use crate::kernel::{Construction, Def, Id, Kind, Value};
use crate::script::split_call;

pub const NAME: &str = "AttachCopyToView";

/// The label of the hidden matrix.
const MATRIX: &str = "\0attach";

/// The separate definedness cell of a function copy.
const FUNCTION_DEFINED: u8 = 9;

/// The second view before it is opened (`EuclidianSettings`): the left
/// edge, the top edge and the scales.
const CLOSED_VIEW: [f64; 4] = [-4.3, 6.3, 50.0, 50.0];

/// The two world corners and the two screen points they belong to, then the
/// number of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttachDef {
    pub cell: u8,
    pub view: u32,
    pub points: [u32; 4],
    pub function: bool,
}

impl AttachDef {
    pub(crate) fn number(self) -> Id {
        Id(self.view as usize)
    }

    pub(crate) fn inputs(self) -> impl Iterator<Item = Id> {
        self.points
            .into_iter()
            .map(|id| Id(id as usize))
            .chain([self.number()])
    }

    fn view(self, c: &Construction) -> i32 {
        c.number(self.number()).unwrap_or(f64::NAN) as i32
    }

    /// The reference leaves a function's defined flag false once an
    /// invalid view clears it. View 0 skips the function transformation.
    pub(crate) fn keep_value(self, c: &Construction, previous: Value) -> bool {
        self.function
            && if self.cell == FUNCTION_DEFINED {
                !previous.is_defined()
            } else {
                self.view(c) == 0
            }
    }

    pub(crate) fn compute(self, c: &Construction) -> Option<Value> {
        let view = self.view(c);
        if self.cell == FUNCTION_DEFINED {
            return (0..=2).contains(&view).then_some(Value::Number(1.0));
        }
        let window = match view {
            0 => {
                return Some(Value::Number(f64::from(u8::from(
                    self.cell.is_multiple_of(4),
                ))))
            }
            1 => {
                let [left, _, _, top, xs, ys] = c.view();
                [left, top, xs, ys]
            }
            2 => c
                .second_view()
                .map_or(CLOSED_VIEW, |[left, _, _, top, xs, ys]| [left, top, xs, ys]),
            _ => return None,
        };
        let [left, top, xs, ys] = window;
        let mut points = [(0.0, 0.0); 4];
        for (point, id) in points.iter_mut().zip(self.points) {
            *point = match c.value(Id(id as usize)) {
                Value::Point { x, y } => (x, y),
                _ => return None,
            };
        }
        let [(x1, y1), (x3, y3), screen1, screen3] = points;
        // EuclidianSettings converts the pixel difference in one division.
        // Splitting the division changes the last digits in XML output.
        let (x_zero, y_zero) = (-left * xs, top * ys);
        let world = |(x, y): (f64, f64)| ((x - x_zero) / xs, (y_zero - y) / ys);
        let ((u1, v1), (u3, v3)) = (world(screen1), world(screen3));
        // `MyMath.adjoint` of the rows (x1, y1, 1), (x3, y3, 1), (x1, y3, 1).
        let adjoint = [
            [0.0, -(x3 - x1), x3 * y3 - x1 * y3],
            [-(y1 - y3), 0.0, -(x1 * y3 - x1 * y1)],
            [y1 - y3, -(x1 - x3), x1 * y3 - x3 * y1],
        ];
        let rows = [[u1, u3, u1], [v1, v3, v3], [1.0, 1.0, 1.0]];
        let (row, column) = (usize::from(self.cell / 3), usize::from(self.cell % 3));
        let cell = (0..3).map(|k| rows[row][k] * adjoint[k][column]).sum();
        Some(Value::Number(cell))
    }
}

/// The four points that the command with two arguments takes from the
/// window the view has now.
pub fn corners(c: &Construction, view: f64) -> Result<[String; 4], String> {
    let [xmin, xmax, ymin, ymax, xs, ys] = if view as i32 == 2 {
        c.second_view().ok_or("there is no second graphics view")?
    } else {
        c.view()
    };
    let width = ((xmax - xmin) * xs).round();
    let height = ((ymax - ymin) * ys).round();
    Ok([
        format!("({xmin}, {ymin})"),
        format!("({xmax}, {ymax})"),
        format!("(0, {height})"),
        format!("({width}, 0)"),
    ])
}

/// The object an argument names, or a hidden one made of its text.
fn argument(c: &mut Construction, text: &str, kind: Option<Kind>) -> Result<Id, String> {
    if let Some(id) = c.id(text) {
        return match kind {
            Some(kind) if c.kind(id) != kind => Err(format!("illegal argument `{text}`")),
            _ => Ok(id),
        };
    }
    let label = format!("\0arg{}", c.len());
    // A pin redefines the stroke itself. Its original control points
    // form an anonymous input, not a second visible drawing.
    if kind.is_none() {
        // The raw form keeps the live points of a stroke of the pen.
        match super::stroke::saved_stroke_literal(text) {
            Some((coords, false)) => return c.add_saved_stroke_coords(&label, coords),
            Some((coords, true)) => return c.add_raw_saved_stroke_coords(&label, coords),
            None => {}
        }
    }
    if !crate::expr::argument_object(c, text, &label, kind.unwrap_or(Kind::List)) {
        return Err(format!("illegal argument `{text}`"));
    }
    c.id(&label)
        .ok_or_else(|| format!("illegal argument `{text}`"))
}

pub(crate) fn exec(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    let (NAME, args) = split_call(rhs)? else {
        return None;
    };
    let checkpoint = c.checkpoint();
    let result = attach(c, name, &args);
    if result.is_err() {
        c.discard_since(checkpoint);
    }
    Some(result)
}

fn attach(c: &mut Construction, name: &str, args: &[&str]) -> Result<Option<Id>, String> {
    if !matches!(args.len(), 2 | 6) {
        return Err(format!("`{NAME}` takes 2 or 6 argument(s)"));
    }
    let object = args[0];
    let view = args[1];
    let src = argument(c, object, None)?;
    let kind = c.kind(src);
    if !matches!(
        kind,
        Kind::Point
            | Kind::Vector
            | Kind::Line
            | Kind::Ray
            | Kind::Segment
            | Kind::Circle
            | Kind::Conic
            | Kind::Arc
            | Kind::Sector
            | Kind::Polygon
            | Kind::PolyLine
            | Kind::PenStroke
            | Kind::Curve
            | Kind::Function
            | Kind::Image
            | Kind::List
    ) {
        return Err(format!("illegal argument `{object}`"));
    }
    let view = view_count(c, view)?;
    let points = match &args[2..] {
        [] => corners(c, view.value(c))?,
        points => std::array::from_fn(|k| points[k].to_owned()),
    };
    let view = match view {
        Count::Object(id) => id,
        Count::Literal(v) => {
            let label = format!("\0arg{}", c.len());
            c.add(&label, Def::Number(v)).map_err(|e| e.to_string())?
        }
    };
    let view = u32::try_from(view.0).map_err(|_| "too many objects")?;
    let mut ids = [0; 4];
    for (id, text) in ids.iter_mut().zip(&points) {
        let point = argument(c, text, Some(Kind::Point))?;
        *id = u32::try_from(point.0).map_err(|_| "too many objects")?;
    }
    let function = kind == Kind::Function;
    let mut cells = Vec::with_capacity(10);
    for cell in 0..(9 + u8::from(function)) {
        let label = format!("\0cell{}", c.len());
        let def = MeasureDef::Attach(AttachDef {
            cell,
            view,
            points: ids,
            function,
        });
        c.add(&label, Def::Measure(def))
            .map_err(|e| e.to_string())?;
        cells.push(label);
    }
    let source = src;
    let src = c.label(source).to_owned();
    if function {
        let [d, _, e, _, f, g, _, _, w, defined] = &cells[..] else {
            unreachable!("there are ten function cells")
        };
        let line = format!(
            "{name}(x) = If({defined} == 1, {src}(x * ({w} / {d}) - {e} / {d}) * ({f} / {w}) + {g} / {w})"
        );
        return crate::script::exec(c, &line);
    }
    let label = format!("{MATRIX}{}", c.len());
    let rows = cells
        .chunks(3)
        .map(|row| format!("{{{}}}", row.join(", ")))
        .collect::<Vec<_>>()
        .join(", ");
    if !crate::expr::argument_object(c, &format!("{{{rows}}}"), &label, Kind::List) {
        return Err(format!("`{NAME}` cannot make its matrix"));
    }
    let matrix = c.id(&label).ok_or("the matrix was just added")?;
    if kind == Kind::Segment {
        let ends = ["1", "2"].map(|end| segment_end(c, matrix, &src, end));
        let [a, b] = ends;
        return c
            .add(name, Def::Segment(a?, b?))
            .map(Some)
            .map_err(|e| e.to_string());
    }
    if matches!(kind, Kind::Arc | Kind::Sector) {
        return c
            .add(
                name,
                Def::Arc(super::arc::ArcDef::ApplyMatrix {
                    kind,
                    src: source,
                    matrix,
                }),
            )
            .map(Some)
            .map_err(|e| e.to_string());
    }
    if matches!(kind, Kind::Polygon | Kind::PolyLine | Kind::PenStroke) {
        // The vertices of the copy have no labels.
        let def = Def::Vector(VectorDef::ApplyMatrix {
            matrix,
            src: source,
            kind,
        });
        let id = c.add(name, def).map_err(|e| e.to_string())?;
        // The two-input form captures the current window at creation.
        // Saving after a pan must not pin the original in the new window.
        if kind == Kind::PenStroke
            && args.len() == 2
            && (object.starts_with("$penStroke(") || object.starts_with("$penStrokeRaw("))
        {
            let call = format!("{NAME}({object}, {}, {})", args[1], points.join(", "));
            c.remember_construction_source(id, &call);
        }
        return Ok(Some(id));
    }
    let line = format!("{name} = ApplyMatrix({}, {src})", c.label(matrix));
    crate::script::exec(c, &line)
}

impl Construction {
    /// View zero is an identity transform, even for an attached stroke.
    pub fn stroke_is_pinned(&self, id: Id) -> bool {
        let Def::Vector(VectorDef::ApplyMatrix {
            kind: Kind::PenStroke,
            matrix,
            ..
        }) = self.def(id)
        else {
            return false;
        };
        is_matrix(self, matrix) && self.matrix_follows_view(matrix)
    }

    /// The attachment that the matrix of a copy is computed from.
    fn attachment(&self, matrix: Id) -> Option<AttachDef> {
        // The nested matrix literal is a single expression whose parents
        // are the nine live attachment cells.
        crate::expr::parents(self, &self.def(matrix))
            .into_iter()
            .find_map(|cell| match self.def(cell) {
                Def::Measure(MeasureDef::Attach(attachment)) => Some(attachment),
                _ => None,
            })
    }

    /// Whether the matrix of a copy is one of a graphics view.
    fn matrix_follows_view(&self, matrix: Id) -> bool {
        self.attachment(matrix)
            .is_some_and(|attachment| matches!(attachment.view(self), 1 | 2))
    }

    /// The two corners of the drawing and of the screen that hold the copy
    /// `id` of a stroke, as the arguments of the command. The form with two
    /// arguments took them from the window.
    pub fn attached_stroke_window(&self, id: Id) -> Option<[String; 4]> {
        let Def::Vector(VectorDef::ApplyMatrix { matrix, .. }) = self.def(id) else {
            return None;
        };
        let points = self.attachment(matrix)?.points;
        let mut window: [String; 4] = Default::default();
        for (text, point) in window.iter_mut().zip(points) {
            let Value::Point { x, y } = self.value(Id(point as usize)) else {
                return None;
            };
            *text = format!("({x}, {y})");
        }
        Some(window)
    }

    /// Whether the update of the copy `id` tells its objects twice:
    /// `AlgoAttachCopyToView.compute` ends with `outGeo.updateCascade()`, and
    /// then the algorithm updates its output like any other. It returns
    /// before that for a list, a function, an undefined copy and view zero.
    pub fn copy_updates_itself(&self, id: Id) -> bool {
        if self.label(id).starts_with('\0')
            || self.kind(id) == Kind::List
            || !self.value(id).is_defined()
        {
            return false;
        }
        // the two ends of the copy of a segment read the matrix
        let matrix = self
            .inputs(id)
            .chain(
                self.inputs(id)
                    .filter(|&end| self.label(end).starts_with('\0'))
                    .flat_map(|end| self.inputs(end)),
            )
            .find(|&list| is_matrix(self, list));
        matrix.is_some_and(|matrix| self.matrix_follows_view(matrix))
    }

    /// The original pen stroke that this view attachment transforms.
    /// A pinned free stroke has an anonymous source.
    pub fn attached_stroke_source(&self, id: Id) -> Option<Id> {
        match self.def(id) {
            Def::Vector(VectorDef::ApplyMatrix {
                kind: Kind::PenStroke,
                matrix,
                src,
            }) if is_matrix(self, matrix) => Some(src),
            _ => None,
        }
    }
}

/// Whether the list is the matrix of a copy.
pub(crate) fn is_matrix(c: &Construction, list: Id) -> bool {
    c.label(list).starts_with(MATRIX)
}

/// The image of an end of a segment.
fn segment_end(c: &mut Construction, matrix: Id, segment: &str, end: &str) -> Result<Id, String> {
    let def = PointDef::parse_segment_vertex(c, "Vertex", &[segment, end])
        .ok_or("the segment has no ends")??;
    let mut add = |def| {
        let label = format!("\0arg{}", c.len());
        c.add(&label, def).map_err(|e| e.to_string())
    };
    let src = add(Def::Point(def))?;
    add(Def::Vector(VectorDef::ApplyMatrix {
        matrix,
        src,
        kind: Kind::Point,
    }))
}

/// The number of the view; an undefined constant counts as 0, which the
/// copy of the reference reads as `(int) NaN`.
fn view_count(c: &mut Construction, text: &str) -> Result<Count, String> {
    if let Ok(count) = count_arg(c, text) {
        return Ok(count);
    }
    let illegal = || format!("`{NAME}` needs the number of a view");
    if let Some(id) = c.id(text) {
        if c.kind(id) != Kind::Boolean {
            return Err(illegal());
        }
        let label = format!("\0arg{}", c.len());
        let line = format!("If({text}, 1, 0)");
        return crate::expr::argument_object(c, &line, &label, Kind::Number)
            .then(|| c.id(&label).map(Count::Object))
            .flatten()
            .ok_or_else(illegal);
    }
    if text == "?" {
        return Ok(Count::Literal(0.0));
    }
    argument(c, text, Some(Kind::Number))
        .map(Count::Object)
        .map_err(|_| illegal())
}

#[cfg(test)]
mod tests {
    use crate::kernel::{Kind, Value};
    use crate::script::{exec, load};

    #[test]
    fn a_copy_stays_on_the_screen() {
        let mut c =
            load("A = (1, 2)\nf(x) = x^2\nL = {A, (3, 1)}\ns = Segment(A, (4, 1))").unwrap();
        c.set_view(-4.3, 11.7, -5.7, 6.3, 50.0, 50.0);
        for line in [
            "B = AttachCopyToView(A, 1)",
            "g = AttachCopyToView(f, 1)",
            "y1 = g(0)",
            "M = AttachCopyToView(L, 1)",
            "t = AttachCopyToView(s, 1)",
            "C = AttachCopyToView((3, 4), 1)",
            "D = AttachCopyToView(A, 0)",
        ] {
            exec(&mut c, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        assert_eq!(c.kind(c.id("g").unwrap()), Kind::Function);
        let point =
            |c: &crate::kernel::Construction, label: &str| match c.value(c.id(label).unwrap()) {
                Value::Point { x, y } => (x, y),
                other => panic!("{label} is {other:?}"),
            };
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-9;
        assert!(near(point(&c, "B"), (1.0, 2.0)));
        c.set_view(-3.3, 12.7, -5.7, 6.3, 50.0, 50.0);
        assert!(near(point(&c, "B"), (2.0, 2.0)));
        assert!(near(point(&c, "C"), (4.0, 4.0)));
        assert!(near(point(&c, "D"), (1.0, 2.0)));
        assert!((c.number(c.id("y1").unwrap()).unwrap() - 1.0).abs() < 1e-9);
        let Value::Segment { x1, x2, .. } = c.value(c.id("t").unwrap()) else {
            panic!("t is no segment");
        };
        assert!(near((x1, x2), (2.0, 5.0)));
    }

    #[test]
    fn arguments_that_do_not_fit_are_refused() {
        let mut c = load("A = (1, 2)\nt = \"text\"\nn = 3").unwrap();
        let before = c.len();
        for line in [
            "B = AttachCopyToView(A)",
            "B = AttachCopyToView(A, t)",
            "B = AttachCopyToView(t, 1)",
            "B = AttachCopyToView(n, 1)",
            "B = AttachCopyToView(A, 1, A, n, A, A)",
            "B = AttachCopyToView(A, 2)",
        ] {
            assert!(exec(&mut c, line).is_err(), "{line}");
            assert_eq!(c.len(), before, "{line}");
        }
    }
}
