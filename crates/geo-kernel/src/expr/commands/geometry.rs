// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MyList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNodeEvaluator.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdCAStoOperation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoIdentity.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoTranspose.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoDimension.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdOneListFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTransformation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDilate.java
//   source/shared/common/src/main/java/org/geogebra/common/plugin/Operation.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Geometry and vector commands computed inside expressions.

#[path = "../../algo/conic_coefficients.rs"]
mod conic_coefficients;
#[path = "../../algo/conic_interval.rs"]
mod conic_interval;
pub(super) mod function_roots;
mod transform;

pub(in crate::expr) use transform::transform_list;

use crate::algo::intersect::Hint;
use crate::algo::transform::{zero_dilation, Map};
use crate::algo::vector::{matrix, VectorDef};
use crate::expr::eval::{combine, number_of, slot_val, Ctx, Lists, Val};
use crate::expr::list::{Image, ImageTransform, Slot};
use crate::expr::parse::{list_form, Parser};
use crate::expr::{self, Bin, Elem, Entry, IfMode, ListOp, Node, Raw, Ty, Un, NONE};
use crate::kernel::{Construction, Def, Id, Kind, Value};

use transform::{Invalid, Scalars};

/// The commands of this group (see `commands::is_command`).
pub(super) const NAMES: &[&str] = &[
    "Length",
    "Cross",
    "Dot",
    "Determinant",
    "MatrixRank",
    "Identity",
    "Dimension",
    "Invert",
    "Transpose",
    "ReducedRowEchelonForm",
    "ApplyMatrix",
    "Dilate",
    // the transformations of a list; of one object the script parser computes them
    "Translate",
    "Rotate",
    "Mirror",
    "Reflect",
    "Shear",
    "Stretch",
    "Vector",
    "Direction",
    "UnitVector",
    "OrthogonalVector",
    "PerpendicularVector",
    "UnitOrthogonalVector",
    "UnitPerpendicularVector",
];

pub(super) fn parse(p: &mut Parser, text: &str) -> Result<Option<u32>, String> {
    match text {
        "Length" => p.list_command(length),
        "Distance" => p.list_command(|p, args, _| {
            let &[a, b] = args else { return Ok(None) };
            if [a, b]
                .iter()
                .any(|&i| matches!(p.node(i), Node::Local(_, Elem::Vec)))
                && [a, b].iter().all(|&i| p.is_point_or_vector(i))
            {
                let difference = p.push(Node::Bin(Bin::Sub, a, b));
                return Ok(Some(Node::Un(Un::Abs, difference)));
            }
            Ok(None)
        }),
        "Cross" => p.list_command(cross),
        "Dot" => p.list_command(dot),
        "Determinant" => p.list_command(|_, args, lists| {
            list_form(text, ListOp::Determinant, false, args, lists)
        }),
        "MatrixRank" => {
            p.list_command(|_, args, lists| list_form(text, ListOp::MatrixRank, false, args, lists))
        }
        "Dimension" => p.list_command(dimension),
        "Invert" => p.function_command(|p, args, lists| match (args, lists) {
            (&[a], [false]) if p.uses_function_variable(a) => Ok(Some(
                crate::expr::inverse::symbolic(p, a).unwrap_or(Node::Inverse(a)),
            )),
            _ => list_form(text, ListOp::Invert, false, args, lists),
        }),
        "Dilate" => p.function_command(|p, args, lists| {
            let (src, factor, center) = match *args {
                [src, factor] => (src, factor, NONE),
                [src, factor, center] => (src, factor, center),
                _ => return Ok(None),
            };
            let local_geometry =
                matches!(p.node(src), Node::Local(_, Elem::Object | Elem::Function))
                    || matches!(p.node(src), Node::Dilate(..))
                        && p.checked_type(src)
                            .is_ok_and(|ty| matches!(ty, Ty::Object | Ty::Function));
            Ok(
                (lists[0] || p.uses_function_variable(src) || local_geometry)
                    .then_some(Node::Dilate(src, factor, center)),
            )
        }),
        "Translate" | "Rotate" | "Mirror" | "Reflect" | "Shear" | "Stretch" => {
            p.list_command(|p, args, lists| transform::parse(p, text, args, lists))
        }
        "Transpose" | "ReducedRowEchelonForm" => p.list_command(|p, args, lists| {
            let op = if text == "Transpose" {
                ListOp::Transpose
            } else {
                ListOp::Rref
            };
            if args.len() >= 2
                && lists.iter().all(|&list| !list)
                && (args.iter().all(|&arg| p.is_number(arg))
                    || args.iter().all(|&arg| p.is_point_or_vector(arg)))
            {
                return Ok(Some(Node::ListOp(op, p.wrap_list(args), NONE)));
            }
            list_form(text, op, false, args, lists)
        }),
        "ApplyMatrix" => p.list_command(|p, args, lists| {
            Ok(match (args, lists) {
                (&[matrix, src], [true, true]) => {
                    Some(Node::ListOp(ListOp::ApplyMatrix, matrix, src))
                }
                (&[matrix, src], [true, false]) if p.is_point_or_vector(src) => Some(Node::ListOp(
                    ListOp::ApplyMatrixCoordinates {
                        vector: p.is_vector_argument(src),
                    },
                    matrix,
                    src,
                )),
                _ => None,
            })
        }),
        _ if VectorDef::vector_result(text) => {
            p.list_command(|p, args, lists| Ok(vector(p, text, args, lists)))
        }
        "Identity" => {
            let [n] = p.arguments()?[..] else {
                return Err("`Identity` takes one number".into());
            };
            Ok(Some(identity(p, n)))
        }
        _ => Ok(None),
    }
}

/// Inline coordinates use the same arithmetic in any expression. Named
/// inputs use the script algorithms, which also have their drawing start
/// points and raw line or intersection coordinates.
fn vector(p: &mut Parser, command: &str, args: &[u32], lists: &[bool]) -> Option<Node> {
    let (&[a], [false]) = (args, lists) else {
        return None;
    };
    if matches!(p.node(a), Node::Obj(_)) {
        return None;
    }
    let x = p.push(Node::Un(Un::X, a));
    let y = p.push(Node::Un(Un::Y, a));
    let perpendicular = matches!(
        command,
        "OrthogonalVector"
            | "PerpendicularVector"
            | "UnitOrthogonalVector"
            | "UnitPerpendicularVector"
    );
    let (x, y) = if perpendicular {
        let minus = p.push(Node::MinusOne);
        (p.push(Node::Bin(Bin::Mul, minus, y)), x)
    } else {
        (x, y)
    };
    let tuple = Node::Tuple(x, y);
    let output = if matches!(
        command,
        "UnitVector" | "UnitOrthogonalVector" | "UnitPerpendicularVector"
    ) {
        let pair = p.push(tuple);
        let len = p.push(Node::Un(Un::Abs, pair));
        p.push(Node::Bin(Bin::Div, pair, len))
    } else {
        p.push(tuple)
    };
    Some(Node::Vector(output))
}

fn dimension(p: &mut Parser, args: &[u32], lists: &[bool]) -> Result<Option<Node>, String> {
    if let (&[a], [true]) = (args, lists) {
        let op = if p.is_matrix(a) {
            ListOp::MatrixDimension
        } else {
            ListOp::Dimension
        };
        return Ok(Some(Node::ListOp(op, a, NONE)));
    }
    let (&[a], [false]) = (args, lists) else {
        return Ok(None);
    };
    if matches!(p.node(a), Node::Obj(_)) {
        return Ok(None);
    }
    let x = p.push(Node::Un(Un::X, a));
    let y = p.push(Node::Un(Un::Y, a));
    let defined_x = p.push(Node::Bin(Bin::Equal, x, x));
    let defined_y = p.push(Node::Bin(Bin::Equal, y, y));
    let defined = p.push(Node::Bin(Bin::And, defined_x, defined_y));
    let two = p.push(Node::Num(2.0));
    Ok(Some(Node::If(IfMode::Algo, defined, two, NONE)))
}

fn length(p: &mut Parser, args: &[u32], lists: &[bool]) -> Result<Option<Node>, String> {
    match (args, lists) {
        (&[a], [false]) if p.is_point_or_vector(a) => Ok(Some(Node::Un(Un::Length, a))),
        _ => list_form("Length", ListOp::Length, false, args, lists),
    }
}

/// `ExpressionNodeEvaluator.vectorProduct` for two 2D inputs.
fn cross(p: &mut Parser, args: &[u32], lists: &[bool]) -> Result<Option<Node>, String> {
    if let (&[a, b], [true, true]) = (args, lists) {
        return Ok(Some(Node::ListOp(ListOp::Cross, a, b)));
    }
    let (&[a, b], [false, false]) = (args, lists) else {
        return Err("`Cross` takes two points or vectors, or two lists".into());
    };
    let ax = p.push(Node::Un(Un::X, a));
    let ay = p.push(Node::Un(Un::Y, a));
    let bx = p.push(Node::Un(Un::X, b));
    let by = p.push(Node::Un(Un::Y, b));
    let left = p.push(Node::Bin(Bin::Mul, ax, by));
    let right = p.push(Node::Bin(Bin::Mul, ay, bx));
    Ok(Some(Node::Bin(Bin::Sub, left, right)))
}

fn dot(p: &mut Parser, args: &[u32], lists: &[bool]) -> Result<Option<Node>, String> {
    let &[a, b] = args else {
        return Err("`Dot` takes two arguments".into());
    };
    match lists {
        [true, false] => Err("`Dot` cannot multiply a list by a non-list on its right".into()),
        [true, true] => {
            if let (Node::Obj(a), Node::Obj(b)) = (p.node(a), p.node(b)) {
                return Ok(Some(Node::Cmd(
                    Def::Vector(VectorDef::DotLists(a, b)),
                    Hint::None,
                )));
            }
            Ok(Some(Node::ListOp(ListOp::Dot, a, b)))
        }
        _ => Ok(Some(Node::Bin(Bin::Mul, a, b))),
    }
}

/// Generate the diagonal with the existing bounded list builder.
fn identity(p: &mut Parser, n: u32) -> u32 {
    let one = p.push(Node::Num(1.0));
    let zero = p.push(Node::Num(0.0));
    let number = p.push(Node::Bin(Bin::Add, n, zero));
    let floor = p.push(Node::Un(Un::Floor, number));
    // Floor can snap up within the standard precision. Scale the distance
    // from its result so a representable value just below it still truncates.
    let delta = p.push(Node::Bin(Bin::Sub, number, floor));
    let scale = p.push(Node::Num(2.0_f64.powi(32)));
    let delta = p.push(Node::Bin(Bin::Mul, delta, scale));
    let rounded_up = p.push(Node::Bin(Bin::Less, delta, zero));
    let below = p.push(Node::Bin(Bin::Sub, floor, one));
    let size = p.push(Node::If(IfMode::Algo, rounded_up, below, floor));
    let depth = p.locals.len() as u32;
    let i = p.push(Node::Local(depth, Elem::Num));
    let j = p.push(Node::Local(depth + 1, Elem::Num));
    let on_diagonal = p.push(Node::Bin(Bin::Equal, i, j));
    let entry = p.push(Node::If(IfMode::Algo, on_diagonal, one, zero));
    let row = p.push(Node::Seq(entry, one, size, NONE, depth + 1));
    let matrix = p.push(Node::Seq(row, one, size, NONE, depth));
    p.push(Node::ListOp(ListOp::Identity, matrix, n))
}

/// The type of a list command of this group (see `commands::list_type`).
pub(super) fn list_type(
    op: ListOp,
    elem: Elem,
    numbers: bool,
    _nodes: &[Node],
    tys: &[Ty],
    _l: u32,
    n: u32,
) -> Result<Option<Ty>, String> {
    Ok(match op {
        ListOp::Length
        | ListOp::Determinant
        | ListOp::MatrixRank
        | ListOp::Dot
        | ListOp::Dimension => Some(Ty::Num(0)),
        ListOp::MatrixDimension => Some(Ty::List(Elem::Num)),
        ListOp::Transpose | ListOp::Rref | ListOp::Invert | ListOp::Identity => {
            Some(Ty::List(Elem::List))
        }
        ListOp::ApplyMatrixCoordinates { .. } => Some(Ty::Vec),
        ListOp::ApplyMatrix => match tys[n as usize] {
            ty @ Ty::List(_) => Some(ty),
            _ => return Err("`ApplyMatrix` needs a list to transform".into()),
        },
        ListOp::Cross => {
            let Ty::List(right) = tys[n as usize] else {
                return Err("`Cross` needs two lists".into());
            };
            let right_numbers = matches!(right, Elem::Num | Elem::Bool | Elem::Empty | Elem::Any);
            let result = if numbers && right_numbers || elem == Elem::Vec && right == Elem::Vec {
                Elem::Num
            } else {
                Elem::Any
            };
            Some(Ty::List(result))
        }
        _ => None,
    })
}

/// The value of a list command of this group (see `commands::list_value`).
pub(super) fn list_value<const M: bool>(
    ctx: &Ctx<'_, M>,
    _i: u32,
    op: ListOp,
    l: u32,
    n: u32,
) -> Option<Val> {
    Some(match op {
        ListOp::Length | ListOp::Dimension => {
            Val::N(ctx.list(l).map_or(f64::NAN, |(_, len)| f64::from(len)))
        }
        ListOp::ApplyMatrixCoordinates { vector } => {
            match apply_matrix_coordinates(ctx, l, n, vector).map(Value::cartesian) {
                Some(Value::Point { x, y } | Value::Vector { x, y }) => Val::V(x, y),
                _ => Val::V(f64::NAN, f64::NAN),
            }
        }
        ListOp::Dot => Val::N(dot_lists(ctx, l, n).unwrap_or(f64::NAN)),
        ListOp::Determinant | ListOp::MatrixRank => {
            Val::N(matrix_number(ctx, op, l).unwrap_or(f64::NAN))
        }
        _ => return None,
    })
}

fn dot_lists<const M: bool>(ctx: &Ctx<'_, M>, left: u32, right: u32) -> Option<f64> {
    let lists = ctx.lists?;
    let (a, len) = ctx.list(left)?;
    let (b, other) = ctx.list(right)?;
    if len != other || !lists.charge(u64::from(len)) {
        return None;
    }
    (0..len).try_fold(0.0, |sum, k| {
        let x = number_of(lists.read(ctx.c, a + k))?;
        let y = number_of(lists.read(ctx.c, b + k))?;
        Some(sum + x * y)
    })
}

pub(super) fn makes_list(op: ListOp) -> bool {
    matches!(
        op,
        ListOp::Cross
            | ListOp::Transpose
            | ListOp::Rref
            | ListOp::Invert
            | ListOp::MatrixDimension
            | ListOp::Identity
            | ListOp::ApplyMatrix
    )
}

pub(super) fn list_fn<const M: bool>(
    ctx: &Ctx<'_, M>,
    node: u32,
    op: ListOp,
    l: u32,
    n: u32,
) -> Option<(u32, u32)> {
    if op == ListOp::Cross {
        return cross_lists(ctx, l, n);
    }
    let lists = ctx.lists?;
    if op == ListOp::Identity {
        if ctx.e.stuck.contains(l) {
            return None;
        }
        let size = ctx.full_number(n) as i32;
        if size <= 0 {
            if !lists.over() {
                ctx.e.stuck.insert(l);
            }
            return None;
        }
        return ctx.list(l);
    }
    if op == ListOp::Transpose {
        return transpose(ctx, node, l);
    }
    let (start, len) = ctx.list(l)?;
    if op == ListOp::ApplyMatrix {
        let attached =
            matches!(ctx.node(l), Node::Obj(id) if crate::algo::attach::is_matrix(ctx.c, id));
        let (m, numbers) = lists.with_list(ctx.c, start, len, |list| {
            Some((
                matrix::Matrix::read(list),
                matrix::Matrix::read_numbers(list),
            ))
        })?;
        let source = ctx.list(n).or_else(|| ctx.kept_run(n))?;
        return map_list(
            ctx,
            node,
            source,
            if attached {
                ATTACHED_MATRIX_IMAGES
            } else {
                MATRIX_IMAGES
            },
            Scalars::Reapply {
                invalid: Invalid::Number,
                checks_copy: true,
            },
            |slot| {
                match slot.kind {
                    // a curve, a graph, a polygon or a polyline takes the image
                    // expressions of the direct form, a graph as a curve
                    Kind::Curve | Kind::Function | Kind::Polygon | Kind::PolyLine => {
                        Some(matrix_image(ctx.c, slot, numbers))
                    }
                    Kind::Circle | Kind::Conic if attached => {
                        let mut record = slot.conic(ctx.c)?;
                        m?.conic(&mut record);
                        let value = crate::algo::general_conic::value(slot.kind, &record);
                        Some(Slot::with_conic(record, slot.kind, value))
                    }
                    Kind::Ray if attached => Some(Slot::with_value(
                        Kind::Ray,
                        crate::algo::vector::attached_ray(m?, slot.value)?,
                    )),
                    _ => match m?.apply(slot.value)? {
                        point @ (Value::Point { .. }
                        | Value::HomogeneousPoint { .. }
                        | Value::NormalizedPointAtInfinity { .. }) => Some(Slot::point(point)),
                        Value::Vector { x, y } => Some(Slot::coords(Kind::Vector, x, y)),
                        line @ Value::Line { .. } if attached => Some(Slot::line(line)),
                        _ => None,
                    },
                }
            },
        );
    }
    if op == ListOp::MatrixDimension {
        if len == 0 {
            return None;
        }
        let (_, cols) = lists.read(ctx.c, start).run()?;
        if !lists.charge(u64::from(len)) {
            return None;
        }
        for k in 1..len {
            if lists.read(ctx.c, start + k).run()?.1 != cols {
                return None;
            }
        }
        let out = lists.reserve(2)?;
        lists.set(out, Slot::number(len as f64));
        lists.set(out + 1, Slot::number(cols as f64));
        return Some((out, 2));
    }
    matrix_list_result(ctx, op, (start, len))
}

pub(super) fn matrix_list_result<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: ListOp,
    (start, len): (u32, u32),
) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    // The matrix may borrow the arena. Stage numbers outside it until the
    // borrow ends, then reserve and fill the result's runs.
    let (data, rows, cols) = lists.with_list(ctx.c, start, len, |m| {
        let charge = |work| lists.charge(work);
        let output = |data: &[f64], rows, cols| {
            charge(data.len() as u64).then(|| (data.to_vec(), rows as u32, cols as u32))
        };
        match op {
            ListOp::Rref => matrix::rref(m, charge, output),
            ListOp::Invert => matrix::inverse(m, charge, output),
            _ => unreachable!("no matrix list result for {op:?}"),
        }
    })?;
    let out = lists.reserve(rows)?;
    for (row, entries) in data.chunks_exact(cols as usize).enumerate() {
        let run = lists.reserve(cols)?;
        for (col, &cell) in entries.iter().enumerate() {
            lists.set(run + col as u32, Slot::number(cell));
        }
        lists.set(out + row as u32, Slot::list(run, cols));
    }
    Some((out, rows))
}

/// The image a leaf of a transformed list holds: itself when it is one
/// (`outGeo.set` copies the image of the source list), else the image of
/// its named object under nothing.
fn leaf_image(c: &Construction, slot: &Slot) -> Option<Image> {
    if let Some(image) = slot.image() {
        return Some(image.clone());
    }
    let source = slot.object_id()?;
    Some(match expr::element_slot(c, source) {
        // a copy of a list element stands for what it holds
        Some(copied) => match copied.image() {
            Some(image) => image.clone(),
            None => Image::of(copied.object_id()?, slot.kind),
        },
        None => Image::of(source, slot.kind),
    })
}

/// `transformList` for a polygon or polyline leaf: the image of the polygon
/// (`GeoPolygon.dilate` and `matrixTransform` move its points).
fn poly_image(c: &Construction, slot: &Slot, transform: ImageTransform) -> Option<Slot> {
    let image = leaf_image(c, slot)?.then(transform)?;
    let value = crate::algo::polygon::image_value(c, slot.kind, &image);
    Some(Slot::of_image(image, slot.kind, value))
}

pub(in crate::expr) fn dilate_slot(
    c: &Construction,
    slot: &Slot,
    r: f64,
    sx: f64,
    sy: f64,
) -> Option<Slot> {
    let dilation = ImageTransform::Dilate {
        ratio: r,
        center: (sx, sy),
    };
    match slot.kind {
        Kind::Arc | Kind::Sector => transform::dilated_part(c, slot, Map::Dilate { r, sx, sy }),
        Kind::Circle | Kind::Conic => {
            let mut data = slot.conic(c)?;
            data.dilate(r, (sx, sy));
            let value = crate::algo::general_conic::value(slot.kind, &data);
            Some(Slot::with_conic(data, slot.kind, value))
        }
        Kind::Polygon | Kind::PolyLine => {
            poly_image(c, slot, dilation).or_else(|| Some(Slot::undefined(slot.kind)))
        }
        // `GeoCurveCartesian.dilate` maps the coordinates of the copy and
        // keeps the parameter range of the source
        Kind::Curve => Some(match slot.value {
            Value::Curve { .. } => match leaf_image(c, slot).and_then(|image| image.then(dilation))
            {
                Some(image) => Slot::of_image(image, Kind::Curve, slot.value),
                None => Slot::undefined(Kind::Curve),
            },
            _ => Slot::undefined(Kind::Curve),
        }),
        // `GeoFunction.dilate` leaves the copy undefined at a factor of zero
        Kind::Function => Some(
            match leaf_image(c, slot).and_then(|image| image.then(dilation)) {
                Some(image) if c.value(image.source) == Value::Function && !zero_dilation(r) => {
                    Slot::of_image(image, Kind::Function, Value::Function)
                }
                _ => Slot::undefined(Kind::Function),
            },
        ),
        _ => Some(
            match crate::algo::transform::dilate_element(slot.value, r, sx, sy)? {
                point @ (Value::Point { .. }
                | Value::HomogeneousPoint { .. }
                | Value::NormalizedPointAtInfinity { .. }) => Slot::point(point),
                Value::Vector { x, y } => Slot::coords(Kind::Vector, x, y),
                value @ Value::Segment { x1, y1, x2, y2 }
                    if [x1, y1, x2, y2].into_iter().all(f64::is_finite) =>
                {
                    Slot::with_value(slot.kind, value)
                }
                value @ (Value::Line { .. } | Value::Ray { .. }) => {
                    Slot::with_value(slot.kind, value)
                }
                _ => return None,
            },
        ),
    }
}

/// `transformList` for a curve, a graph, a polygon or a polyline: the image
/// expressions of the direct form under the matrix as it was read, a graph
/// as a curve over the view. A matrix that is not square of size 2 or 3
/// leaves the image undefined.
fn matrix_image(c: &Construction, slot: &Slot, numbers: Option<matrix::Matrix>) -> Slot {
    let image = || {
        let matrix = numbers?;
        let transform = ImageTransform::Matrix(matrix);
        match slot.kind {
            Kind::Polygon | Kind::PolyLine => poly_image(c, slot, transform),
            Kind::Function if slot.value == Value::Function => {
                let image = leaf_image(c, slot).and_then(|image| image.then(transform))?;
                // `AlgoApplyMatrix.getResultTemplate`: a GeoCurveCartesian
                let range = crate::algo::curve::function_graph_range(c, image.source)?;
                matches!(range, Value::Curve { .. })
                    .then(|| Slot::of_image(image, Kind::Curve, range))
            }
            Kind::Curve => match slot.value {
                Value::Curve { .. } => Some(Slot::of_image(
                    leaf_image(c, slot)?.then(transform)?,
                    Kind::Curve,
                    slot.value,
                )),
                _ => None,
            },
            _ => None,
        }
    };
    image().unwrap_or_else(|| Slot::undefined(leaf_kind(slot)))
}

/// The element kinds `ApplyMatrix` maps besides points and vectors
/// (`isMatrixTransformable`).
const MATRIX_IMAGES: &[Kind] = &[Kind::Curve, Kind::Function, Kind::Polygon, Kind::PolyLine];
const ATTACHED_MATRIX_IMAGES: &[Kind] = &[
    Kind::Curve,
    Kind::Function,
    Kind::Polygon,
    Kind::PolyLine,
    Kind::Line,
    Kind::Ray,
    Kind::Circle,
    Kind::Conic,
];

/// The element kinds `Dilate` maps besides points and vectors.
const DILATED: &[Kind] = &[
    Kind::Segment,
    Kind::Line,
    Kind::Ray,
    Kind::Circle,
    Kind::Conic,
    Kind::Arc,
    Kind::Sector,
    Kind::Polygon,
    Kind::PolyLine,
    Kind::Curve,
    Kind::Function,
];

/// `transformList` of `AlgoDilate`: the dilation by `r` from `(sx, sy)`.
pub(in crate::expr) fn dilate_list<const M: bool>(
    ctx: &Ctx<'_, M>,
    node: u32,
    source: (u32, u32),
    r: f64,
    sx: f64,
    sy: f64,
) -> Option<(u32, u32)> {
    map_list(
        ctx,
        node,
        source,
        DILATED,
        Scalars::Reapply {
            invalid: Invalid::Any,
            checks_copy: false,
        },
        |slot| dilate_slot(ctx.c, slot, r, sx, sy),
    )
}

/// The kind an undefined image leaf keeps: its own for a polygon or a
/// polyline, a curve otherwise.
fn leaf_kind(slot: &Slot) -> Kind {
    match slot.kind {
        Kind::Polygon | Kind::PolyLine => slot.kind,
        _ => Kind::Curve,
    }
}

/// The last output of the transformation at `node`: its slots, how many of
/// them are the elements of the list, and the output it maps again. The root
/// keeps it as its value, except for a list that is undefined for good.
fn kept_output<'a, const M: bool>(
    ctx: &Ctx<'a, M>,
    node: u32,
) -> (&'a [Slot], u32, Option<&'a crate::expr::TransformActive>) {
    let e = ctx.e;
    match (e.raw, e.root_transform.as_ref()) {
        (crate::expr::Raw::List(len), Some(active)) if node == e.root => {
            return (&e.items, len, Some(active));
        }
        _ => {}
    }
    e.nested_transforms
        .get(&node)
        .map_or((&[], 0, None), |out| {
            (&out.items, out.len, Some(&out.active))
        })
}

/// Transform leaves in depth-first order (`AlgoTransformation.
/// transformList`): the elements whose kind is `kinds`, a point or a
/// vector are mapped, the others are copied, while the transformation
/// reuses its last mapped output. `scalars` says what happens to an
/// element that is not mapped (see [`Scalars`]).
pub(in crate::expr) fn map_list<const M: bool>(
    ctx: &Ctx<'_, M>,
    node: u32,
    (start, len): (u32, u32),
    kinds: &'static [Kind],
    scalars: Scalars,
    transform: impl Fn(&Slot) -> Option<Slot>,
) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    let transformable = |kind| matches!(kind, Kind::Point | Kind::Vector) || kinds.contains(&kind);
    let transformed = |slot: Slot| match transform(&slot) {
        Some(slot) => slot,
        None => Slot::undefined(slot.kind),
    };
    let out = lists.reserve(len)?;
    let mut pending = Vec::new();
    // AlgoTransformation keeps the output slot at each existing index.
    let root = node == ctx.e.root;
    let retain = !root && ctx.locals.is_none();
    let (previous_items, previous_len, previous_active) = kept_output(ctx, node);
    let previous_index = previous_active.and_then(|active| active.index);
    let previous_leaf = previous_active.and_then(|active| {
        active
            .index
            .map(|index| &previous_items[index as usize])
            .or(active.detached.as_deref())
    });
    let mut current = (start, out, len, (0, previous_len));
    let mut active = None;
    // When a scalar precedes the retained active slot, the transformation
    // changes that point before the traversal reaches the slot.
    let mut pending_value: Option<Slot> = None;
    loop {
        let (source, target, size, (prior, prior_len)) = current;
        if size == 0 {
            let Some(next) = pending.pop() else {
                if root || retain {
                    let detached = if active.is_none() {
                        pending_value
                            .or_else(|| previous_leaf.cloned())
                            .map(Box::new)
                    } else {
                        None
                    };
                    lists.remember_transform(
                        node,
                        out,
                        len,
                        crate::expr::TransformActive {
                            index: active,
                            detached,
                        },
                        root,
                    );
                }
                return Some((out, len));
            };
            current = next;
            continue;
        }
        if !lists.charge(if retain { 2 } else { 1 }) {
            return None;
        }
        let previous = (prior_len > 0).then(|| &previous_items[prior as usize]);
        current = (
            source + 1,
            target + 1,
            size - 1,
            (prior + 1, prior_len.saturating_sub(1)),
        );
        let slot = lists.read(ctx.c, source);
        let retains_number =
            slot.kind == Kind::Point && previous.is_some_and(|out| out.kind == Kind::Number);
        let result = if let Some((list, len)) = slot.run() {
            let dest = lists.reserve(len)?;
            if len != 0 {
                pending.push(current);
                current = (
                    list,
                    dest,
                    len,
                    previous.and_then(Slot::run).unwrap_or((0, 0)),
                );
            }
            Slot::list(dest, len)
        } else if transformable(slot.kind) && !retains_number {
            active = Some(target);
            let slot = match previous.map(|p| p.kind) {
                Some(kind @ (Kind::Point | Kind::Vector))
                    if matches!(slot.kind, Kind::Point | Kind::Vector) && kind != slot.kind =>
                {
                    match slot.value {
                        Value::Vector { x, y } => Slot::coords(Kind::Point, x, y),
                        // GeoVector.set uses the point's raw x and y.
                        // GeoPoint.getCoordsInD3 supplies a zero spatial z.
                        Value::Point { x, y }
                        | Value::HomogeneousPoint { x, y, .. }
                        | Value::NormalizedPointAtInfinity { x, y } => {
                            Slot::coords(Kind::Vector, x, y)
                        }
                        _ => Slot::undefined(kind),
                    }
                }
                _ => slot,
            };
            transformed(slot)
        } else if let Some((start, len)) = previous
            .filter(|_| slot.kind.is_number())
            .and_then(Slot::run)
        {
            // GeoList.set(number) keeps the elements and changes the selection.
            let (list, retained_active) = copy_transform_template(
                lists,
                previous_items,
                start,
                len,
                if retain { 2 } else { 1 },
                previous_index,
                pending_value.as_ref(),
            )?;
            if let Some(leaf) = active.or(retained_active) {
                lists.set(leaf, transformed(lists.read(ctx.c, leaf)));
                active = Some(leaf);
            } else if let Some(previous) = previous_leaf {
                let point = pending_value.take().unwrap_or_else(|| previous.clone());
                pending_value = Some(transformed(point));
            }
            list
        } else if slot.kind.is_number() && previous.is_some_and(|p| p.kind == Kind::Point) {
            // GeoPoint.set copies a number as (value, 0) into the old point.
            active = Some(target);
            let point = match slot.value {
                Value::Number(x) => Slot::coords(Kind::Point, x, 0.0),
                _ => Slot::undefined(Kind::Point),
            };
            transformed(point)
        } else {
            let mut copied = true;
            if let Some(Scalars::Reapply { checks_copy, .. }) =
                // a nested list is never reapplied, defined or not
                (scalars != Scalars::Copy && slot.kind != Kind::List).then_some(scalars)
            {
                // the copy of the element: a point read as a number is undefined
                let copy_defined = !retains_number && slot.is_defined();
                if checks_copy && !copy_defined {
                    // `AlgoRotatePoint`, `AlgoMirror`, `AlgoShearOrStretch` and
                    // `AlgoApplyMatrix` stop here, before they map the
                    // retained output again
                } else if let Some(leaf) = active {
                    lists.set(leaf, transformed(lists.read(ctx.c, leaf)));
                } else if let Some(previous) = previous_leaf {
                    let point = pending_value.take().unwrap_or_else(|| previous.clone());
                    pending_value = Some(transformed(point));
                } else if !retains_number {
                    // AlgoApplyMatrix and AlgoDilate reuse the most recent
                    // transformable template across nested lists. Before
                    // any such template exists, a numeric item raises an
                    // error when the command is constructed.
                    match scalars {
                        Scalars::Reapply {
                            invalid: Invalid::Element,
                            ..
                        } => copied = false,
                        Scalars::Reapply { invalid, .. } => {
                            // a number for both rules; a boolean and a text only for `Any`
                            if invalid.rejects(slot.kind) {
                                lists.invalid_transform_list.set(true);
                            }
                            return None;
                        }
                        Scalars::Copy => unreachable!("checked above"),
                    }
                }
            }
            if retains_number {
                // GeoNumeric.set evaluates the incoming point as a number.
                Slot::undefined(Kind::Number)
            } else if copied {
                slot
            } else {
                Slot::undefined(slot.kind)
            }
        };
        lists.set(target, result);
    }
}

/// Copies a retained output list and locates its active output, when present.
fn copy_transform_template(
    lists: &Lists,
    items: &[Slot],
    start: u32,
    len: u32,
    work_per_slot: u64,
    active: Option<u32>,
    pending_value: Option<&Slot>,
) -> Option<(Slot, Option<u32>)> {
    let out = lists.reserve(len)?;
    let mut pending = vec![(start, out, len)];
    let mut retained_active = None;
    while let Some((source, target, len)) = pending.pop() {
        if len == 0 {
            continue;
        }
        if !lists.charge(work_per_slot) {
            return None;
        }
        pending.push((source + 1, target + 1, len - 1));
        let slot = &items[source as usize];
        if let Some((start, len)) = slot.run() {
            let out = lists.reserve(len)?;
            lists.set(target, Slot::list(out, len));
            pending.push((start, out, len));
        } else {
            if Some(source) == active {
                retained_active = Some(target);
                lists.set(target, pending_value.unwrap_or(slot).clone());
            } else {
                lists.set(target, slot.clone());
            }
        }
    }
    Some((Slot::list(out, len), retained_active))
}

pub(in crate::expr) fn apply_matrix_coordinates<const M: bool>(
    ctx: &Ctx<'_, M>,
    matrix: u32,
    src: u32,
    vector: bool,
) -> Option<Value> {
    let lists = ctx.lists?;
    let (start, len) = ctx.list(matrix)?;
    let matrix = lists.with_list(ctx.c, start, len, matrix::Matrix::read)?;
    let source = match ctx.e.nodes[src as usize] {
        Node::Obj(id) => ctx.c.stored_value(id),
        _ => {
            let Val::V(x, y) = ctx.full(src).val else {
                return None;
            };
            if vector {
                Value::Vector { x, y }
            } else {
                Value::Point { x, y }
            }
        }
    };
    matrix.apply(source)
}

fn cross_lists<const M: bool>(ctx: &Ctx<'_, M>, left: u32, right: u32) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    let (a, len) = ctx.list(left)?;
    let (b, other) = ctx.list(right)?;
    if len != other || len == 0 {
        return Some((lists.len(), 0));
    }
    if !matches!(len, 2 | 3) || !lists.charge(u64::from(len)) {
        return None;
    }
    let product = |i, j| {
        let x = lists.read(ctx.c, a + i);
        let y = lists.read(ctx.c, b + j);
        cross_arithmetic(ctx, Bin::Mul, x, y, 0)
    };
    let component = |i, j| cross_arithmetic(ctx, Bin::Sub, product(i, j)?, product(j, i)?, 0);
    let start = lists.reserve(3)?;
    let (x, y) = if len == 3 {
        (component(1, 2)?, component(2, 0)?)
    } else {
        (Slot::number(0.0), Slot::number(0.0))
    };
    for (k, value) in [x, y, component(0, 1)?].into_iter().enumerate() {
        lists.set(start + k as u32, value);
    }
    Some((start, 3))
}

/// MyList.vectorProduct computes the component expressions with
/// MyList.apply, so a row list can be a component of the result.
fn cross_arithmetic<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: Bin,
    left: Slot,
    right: Slot,
    depth: u32,
) -> Option<Slot> {
    let left_run = left.run();
    let right_run = right.run();
    let len = match (left_run, right_run) {
        (None, None) => return Some(combine(op, slot_val(&left), slot_val(&right), false)),
        (Some((_, a)), Some((_, b))) if a != b => 0,
        (Some((_, len)), _) | (_, Some((_, len))) => len,
    };
    let lists = ctx.lists?;
    if depth >= expr::MAX_DEPTH || !lists.charge(u64::from(len)) {
        return None;
    }
    let start = lists.reserve(len)?;
    for i in 0..len {
        let x = left_run.map_or_else(|| left.clone(), |(run, _)| lists.read(ctx.c, run + i));
        let y = right_run.map_or_else(|| right.clone(), |(run, _)| lists.read(ctx.c, run + i));
        lists.set(start + i, cross_arithmetic(ctx, op, x, y, depth + 1)?);
    }
    Some(Slot::list(start, len))
}

fn matrix_number<const M: bool>(ctx: &Ctx<'_, M>, op: ListOp, matrix: u32) -> Option<f64> {
    let lists = ctx.lists?;
    let (start, len) = ctx.list(matrix)?;
    lists.with_list(ctx.c, start, len, |matrix| {
        let charge = |work| lists.charge(work);
        if op == ListOp::Determinant {
            matrix::determinant(matrix, charge)
        } else {
            matrix::rank(matrix, charge)
        }
    })
}

impl Construction {
    /// Store an argument tree without creating a labelled construction object.
    pub(crate) fn store_intersection_argument(
        &mut self,
        text: &str,
    ) -> Result<(u32, Kind), String> {
        let parsed = crate::expr::parse::parse(self, text)?;
        let kind = match (parsed.uses_var, parsed.tys[parsed.root as usize]) {
            (false, Ty::Num(1)) => Kind::Angle,
            (false, Ty::Num(_)) => Kind::Number,
            (false, Ty::Vec) => Kind::Point,
            _ => return Err(format!("invalid intersection argument `{text}`")),
        };
        let index = u32::try_from(self.exprs.entries.len())
            .map_err(|_| "too many expression arguments".to_string())?;
        let entry = Entry::new(self, parsed, false);
        self.exprs.entries.push(entry);
        Ok((index, kind))
    }

    pub(crate) fn intersection_argument_parents(&self, index: u32) -> Option<&[Id]> {
        Some(&self.exprs.entries.get(index as usize)?.parents)
    }

    /// The x coordinate of an anonymous free seed point.
    pub(crate) fn free_intersection_seed(&self, index: u32) -> Option<f64> {
        let entry = self.exprs.entries.get(index as usize)?;
        // The XML reader lowers an inline point to a hidden construction
        // object before dispatching Intersect.
        if let Node::Obj(id) = entry.nodes[entry.root as usize] {
            return (self.label(id).starts_with('\0')
                && matches!(self.def(id), Def::FreePoint { .. }))
            .then(|| self.point(id).map(|(x, _)| x))
            .flatten();
        }
        if !entry.parents.is_empty()
            || entry
                .nodes
                .iter()
                .any(|node| matches!(node, Node::Random(..) | Node::RandomList(..)))
        {
            return None;
        }
        match self.intersection_argument_value(index)? {
            Raw::Vec(x, y) if x.is_finite() && y.is_finite() => Some(x),
            _ => None,
        }
    }

    pub(crate) fn intersection_argument_value(&self, index: u32) -> Option<Raw> {
        let entry = self.exprs.entries.get(index as usize)?;
        let lists = entry.lists.then(|| expr::eval::Lists::new(Vec::new()));
        Some(expr::eval::root(self, entry, lists.as_ref()).0)
    }
}

/// AlgoTranspose clears an empty result without changing its defined flag.
fn transpose<const M: bool>(ctx: &Ctx<'_, M>, node: u32, input: u32) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    let result = (|| {
        let (start, len) = ctx.list(input)?;
        if len == 0 {
            return (!ctx
                .e
                .list_history
                .records()
                .invalid_transposes
                .contains(&node))
            .then(|| (lists.len(), 0));
        }
        if !lists.charge(u64::from(len)) {
            return None;
        }
        let rows = (start..start + len)
            .map(|index| ctx.transpose_row(lists.read(ctx.c, index)))
            .collect::<Option<Vec<_>>>()?;
        let cols = rows[0].1;
        if !lists.charge(u64::from(len) * u64::from(cols))
            || rows.iter().any(|&(_, width)| width != cols)
        {
            return None;
        }
        let out = lists.reserve(cols)?;
        for col in 0..cols {
            let column = lists.reserve(len)?;
            for (row, &(source, _)) in rows.iter().enumerate() {
                lists.set(column + row as u32, lists.read(ctx.c, source + col));
            }
            lists.set(out + col, Slot::list(column, len));
        }
        Some((out, cols))
    })();
    if !lists.over() {
        let mut history = ctx.e.list_history.records();
        let changed = if result.is_some() {
            history.invalid_transposes.remove(&node)
        } else {
            history.invalid_transposes.insert(node)
        };
        if changed {
            history.revision = history.revision.wrapping_add(1);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Element;
    use crate::script::load;

    #[test]
    fn cross_uses_nested_list_arithmetic_for_each_component() {
        let c = load("a = Cross({{1, 2}, {3, 4}}, {{5, 6}, {7, 8}})\n                      b = Cross((0, 1), (2, 0))\nc = Cross((0, 1), (0, 2))")
            .unwrap();
        let a = c.elements(c.id("a").unwrap()).unwrap();
        assert_eq!(a.len(), 3);
        for i in 0..2 {
            assert!(matches!(
                a.get(i),
                Some(Element::Value(_, Value::Number(0.0)))
            ));
        }
        let Some(Element::List(z)) = a.get(2) else {
            panic!("the third component must be a list");
        };
        assert_eq!(z.len(), 2);
        assert!((0..2).all(|i| matches!(z.get(i), Some(Element::Value(_, Value::Number(-8.0))))));
        assert_eq!(c.value(c.id("b").unwrap()), Value::Number(-2.0));
        assert_eq!(c.value(c.id("c").unwrap()), Value::Number(0.0));
    }
}
