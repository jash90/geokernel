// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTransformation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTranslate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRotate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoRotatePoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMirror.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoShearOrStretch.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPolyLine.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Transformations of a list inside an expression ([`Node::Transform`]):
//! `transformList` of `AlgoTranslate`, `AlgoRotate`, `AlgoRotatePoint`,
//! `AlgoMirror` and `AlgoShearOrStretch`.
//!
//! The transformation is read once, as a map of the plane or as the
//! inversion in a circle, and maps every element: a point, a vector, a
//! segment, a line, a ray, a conic or a part of a conic in place, a
//! polygon, a polyline, a curve or a function as an image of its object
//! ([`Image`]). A function stays a function under `Translate` and under a
//! mirror in a point; the other transformations make the curve of its
//! graph. An element the transformation cannot map (a number, a boolean or
//! a text) is copied, and the retained output of the last mapped element is
//! mapped again (see [`Scalars`]).

use crate::algo::conic_nd::ConicData;
use crate::algo::predicate;
use crate::algo::transform::{shear_stretch_line, shear_stretch_vector, Map};
use crate::expr::eval::{Ctx, Val};
use crate::expr::list::Slot;
use crate::expr::{Node, TransformOp, NONE};
use crate::kernel::{Kind, Value};

mod leaf;

use super::{kept_output, map_list};
use crate::expr::parse::Parser;
pub(super) use leaf::dilated_part;
use leaf::{mapped, Step};

/// What a transformation does with an element it cannot map (a number, a
/// boolean or a text). `AlgoTransformation` keeps the output of the last
/// element it mapped and, for such an element, maps that output again after
/// copying the element into its own slot; `AlgoRotate` copies and leaves it
/// at that.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::expr) enum Scalars {
    Reapply {
        invalid: Invalid,
        /// The reference stops when the copy of the element is undefined,
        /// before it maps the retained output again (`AlgoRotatePoint`,
        /// `AlgoMirror`, `AlgoShearOrStretch`, `AlgoApplyMatrix`); the
        /// others check the retained output itself (`AlgoDilate`,
        /// `AlgoTranslate`).
        checks_copy: bool,
    },
    Copy,
}

/// Which elements without a retained output to map again end the
/// transformation: the reference finds no output and stops with an error.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::expr) enum Invalid {
    /// A number, a boolean and a text (`AlgoDilate`, `AlgoRotatePoint`,
    /// `AlgoMirror`, `AlgoShearOrStretch`).
    Any,
    /// Only a number (`AlgoApplyMatrix`); the others leave the list undefined.
    Number,
    /// None: the element is undefined (`AlgoTranslate`).
    Element,
}

impl Invalid {
    pub(in crate::expr) fn rejects(self, kind: Kind) -> bool {
        kind.is_number() || self == Self::Any && matches!(kind, Kind::Boolean | Kind::Text)
    }
}

/// The element kinds a transformation of this file maps besides points
/// and vectors.
const MAPPED: &[Kind] = &[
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

/// A transformation of a list as it was read: a map of the plane, the
/// mirror in a conic, or nothing because the vector or the mirror is
/// not defined.
pub(super) enum Read {
    Map { map: Map, flip: bool },
    Invert(Box<ConicData>),
    Undefined,
}

/// Parses `Translate(list, vector)`, `Rotate(list, angle[, point])`,
/// `Mirror(list, point | line | circle)` (also `Reflect`),
/// `Shear(list, line | vector, number)` and `Stretch(list, line, number)`
/// or `Stretch(list, vector)`. A source that is no list is left to the
/// script parser, which transforms one object.
pub(super) fn parse(
    p: &mut Parser,
    text: &str,
    args: &[u32],
    lists: &[bool],
) -> Result<Option<Node>, String> {
    let Some((&src, rest)) = args.split_first() else {
        return Ok(None);
    };
    if !lists[0] {
        return Ok(None);
    }
    let op = match text {
        "Translate" => TransformOp::Translate,
        "Rotate" => TransformOp::Rotate,
        "Mirror" | "Reflect" => TransformOp::Mirror,
        "Shear" => TransformOp::Shear,
        _ => TransformOp::Stretch,
    };
    let point = |i: u32| p.is_point_or_vector(i) && p.coordinate_kind(i) != Some(Kind::Vector);
    let vector = |i: u32| p.coordinate_kind(i) == Some(Kind::Vector);
    let number = |i: u32| p.is_number(i);
    let line = |i: u32| {
        object_kind(p, i).is_some_and(|k| matches!(k, Kind::Line | Kind::Segment | Kind::Ray))
    };
    let circle =
        |i: u32| object_kind(p, i).is_some_and(|k| matches!(k, Kind::Circle | Kind::Conic));
    let node = match (op, rest) {
        (TransformOp::Translate, &[v]) if point(v) || vector(v) => {
            Node::Transform(op, src, v, NONE)
        }
        (TransformOp::Rotate, &[angle]) if number(angle) => Node::Transform(op, src, angle, NONE),
        (TransformOp::Rotate, &[angle, center]) if number(angle) && point(center) => {
            Node::Transform(op, src, angle, center)
        }
        (TransformOp::Mirror, &[mirror]) if point(mirror) || line(mirror) || circle(mirror) => {
            Node::Transform(op, src, mirror, NONE)
        }
        (TransformOp::Shear, &[axis, ratio]) if (line(axis) || vector(axis)) && number(ratio) => {
            Node::Transform(op, src, axis, ratio)
        }
        (TransformOp::Stretch, &[axis, ratio]) if line(axis) && number(ratio) => {
            Node::Transform(op, src, axis, ratio)
        }
        (TransformOp::Stretch, &[v]) if vector(v) => Node::Transform(op, src, v, NONE),
        _ => {
            return Err(match op {
                TransformOp::Translate => "`Translate` needs a list and a vector".into(),
                TransformOp::Rotate => {
                    "`Rotate` needs a list and an angle, with an optional point".into()
                }
                TransformOp::Mirror => {
                    "`Mirror` needs a list and a point, a line or a circle".into()
                }
                TransformOp::Shear => {
                    "`Shear` needs a list, a line or a vector, and a number".into()
                }
                TransformOp::Stretch => {
                    "`Stretch` needs a list, a line and a number, or a list and a vector".into()
                }
            })
        }
    };
    Ok(Some(node))
}

/// The kind of the object an argument names, directly or by a command.
fn object_kind(p: &Parser, i: u32) -> Option<Kind> {
    match p.node(i) {
        Node::Obj(id) => Some(p.c.kind(id)),
        Node::Cmd(def, _) => Some(def.kind()),
        _ => None,
    }
}

/// Maps the list `(start, len)` by the transformation `op` with its
/// arguments `second` and `third` ([`NONE`] when absent).
pub(in crate::expr) fn transform_list<const M: bool>(
    ctx: &Ctx<'_, M>,
    node: u32,
    op: TransformOp,
    second: u32,
    third: u32,
    source: (u32, u32),
) -> Option<(u32, u32)> {
    let step = read(ctx, op, second, third);
    // a function stays a function under a translation and a mirror in a point
    let to_curve = !matches!(
        step,
        Read::Map {
            map: Map::Translate { .. } | Map::Point { .. },
            ..
        }
    );
    // `AlgoRotate` has no retained output to map again; `AlgoTranslate`
    // leaves a scalar undefined where the others find no output
    let scalars = match op {
        TransformOp::Translate => Scalars::Reapply {
            invalid: Invalid::Element,
            checks_copy: false,
        },
        TransformOp::Rotate if third == NONE => Scalars::Copy,
        // `AlgoRotatePoint`, `AlgoMirror` and `AlgoShearOrStretch` check the copy
        _ => Scalars::Reapply {
            invalid: Invalid::Any,
            checks_copy: true,
        },
    };
    // `AlgoMirror` checks the mirror before its list and sets the output list
    // undefined; nothing in the algorithm defines it again, but its elements
    // are still mapped
    let undefined = op == TransformOp::Mirror && matches!(step, Read::Undefined);
    if undefined {
        ctx.e.stuck.insert(node);
    }
    let image = match step {
        // `AlgoTranslate` sets every element of its list undefined and keeps the list
        Read::Undefined => undefined_elements(ctx, node, source),
        Read::Map { map, flip } => map_list(ctx, node, source, MAPPED, scalars, |slot| {
            mapped(ctx.c, slot, to_curve, false, &Step::Map { map, flip })
        }),
        Read::Invert(conic) => {
            let step = Step::Invert(&conic);
            map_list(ctx, node, source, MAPPED, scalars, |slot| {
                mapped(ctx.c, slot, to_curve, true, &step)
            })
        }
    };
    if op == TransformOp::Mirror && (undefined || ctx.e.stuck.contains(node)) {
        let (start, len) = image?;
        ctx.hide_list(node, start, len);
        return None;
    }
    image
}

/// Reads the transformation: the values its arguments have now.
fn read<const M: bool>(ctx: &Ctx<'_, M>, op: TransformOp, second: u32, third: u32) -> Read {
    let c = ctx.c;
    match op {
        // `AlgoTranslate`: an undefined vector leaves every element undefined;
        // an infinite one is defined and maps like any other
        TransformOp::Translate => match coordinates(ctx, second) {
            (x, y) if x.is_nan() || y.is_nan() => Read::Undefined,
            (x, y) => Read::Map {
                map: Map::Translate { x, y },
                flip: false,
            },
        },
        TransformOp::Rotate => {
            let (qx, qy) = if third == NONE {
                (0.0, 0.0)
            } else {
                coordinates(ctx, third)
            };
            Read::Map {
                map: Map::Rotate {
                    phi: ctx.full_number(second),
                    qx,
                    qy,
                },
                flip: false,
            }
        }
        TransformOp::Mirror => {
            let point = match ctx.node(second) {
                Node::Obj(id) if c.kind(id) == Kind::Point => c.point(id),
                Node::Obj(_) => None,
                _ => match ctx.full(second).val {
                    Val::V(x, y) | Val::C(x, y) => Some((x, y)),
                    _ => None,
                },
            };
            if let Some((qx, qy)) = point.filter(|(x, y)| !x.is_nan() && !y.is_nan()) {
                return Read::Map {
                    map: Map::Point { qx, qy },
                    flip: false,
                };
            }
            let Node::Obj(id) = ctx.node(second) else {
                // an inline segment, or an undefined point
                return match axis(ctx, second) {
                    Axis::Line((a, b, z)) if crate::algo::line_value(a, b, z).is_some() => {
                        Read::Map {
                            map: Map::Line { a, b, c: z },
                            flip: false,
                        }
                    }
                    _ => Read::Undefined,
                };
            };
            match c.kind(id) {
                Kind::Line | Kind::Segment | Kind::Ray => match c.raw_carrier(id) {
                    Some((a, b, z)) if crate::algo::line_value(a, b, z).is_some() => Read::Map {
                        map: Map::Line { a, b, c: z },
                        flip: false,
                    },
                    _ => Read::Undefined,
                },
                Kind::Circle | Kind::Conic => match c.conic(id) {
                    // a conic that is not a circle is a mirror too: what it
                    // does depends on the element
                    Some(k) if k.defined => Read::Invert(Box::new(k)),
                    _ => Read::Undefined,
                },
                _ => Read::Undefined,
            }
        }
        TransformOp::Shear | TransformOp::Stretch => {
            let ratio = (third != NONE).then(|| ctx.full_number(third));
            let shear = op == TransformOp::Shear;
            let map = match axis(ctx, second) {
                // the vector branch ignores the ratio: the vector's length is the factor
                Axis::Vector(v) => shear_stretch_vector(v, axis_start(ctx, second), shear),
                Axis::Line(line) => match ratio {
                    Some(n) => shear_stretch_line(line, n, shear),
                    // `Stretch(list, vector)` with a line is not a form of the reference
                    None => Some(nan_matrix()),
                },
            };
            // a stretch by a negative ratio turns the ends of a part; a shear
            // and a stretch along a vector keep them
            let flip = !shear && ratio.is_some_and(|n| n < 0.0);
            Read::Map {
                map: map.unwrap_or_else(nan_matrix),
                flip,
            }
        }
    }
}

/// A map whose every number is NaN: the images of an undefined axis.
fn nan_matrix() -> Map {
    Map::Matrix {
        qx: f64::NAN,
        qy: f64::NAN,
        m: [f64::NAN; 4],
    }
}

/// The start point of the vector `node`: the origin for a vector written
/// by its coordinates.
fn axis_start<const M: bool>(ctx: &Ctx<'_, M>, node: u32) -> (f64, f64) {
    match ctx.node(node) {
        Node::Obj(id) => crate::algo::vector::start(ctx.c, id).unwrap_or((0.0, 0.0)),
        Node::Cmd(def, _) => crate::algo::vector::start_of_def(ctx.c, def).unwrap_or((0.0, 0.0)),
        _ => (0.0, 0.0),
    }
}

pub(super) enum Axis {
    Line((f64, f64, f64)),
    Vector((f64, f64)),
}

/// The line or the vector at `node`.
fn axis<const M: bool>(ctx: &Ctx<'_, M>, node: u32) -> Axis {
    let named = match ctx.node(node) {
        Node::Obj(id) => match ctx.c.kind(id) {
            Kind::Line | Kind::Segment | Kind::Ray => {
                return Axis::Line(ctx.c.raw_carrier(id).unwrap_or((f64::NAN, 0.0, 0.0)))
            }
            _ => Some(ctx.c.value(id)),
        },
        Node::Cmd(def, hint) => ctx.c.command_value(def, hint),
        _ => None,
    };
    match named {
        Some(value @ (Value::Line { .. } | Value::Segment { .. } | Value::Ray { .. })) => {
            Axis::Line(predicate::line_of_value(&value))
        }
        Some(Value::Vector { x, y }) => Axis::Vector((x, y)),
        _ => Axis::Vector(coordinates(ctx, node)),
    }
}

/// The coordinates of a point or a vector node.
fn coordinates<const M: bool>(ctx: &Ctx<'_, M>, node: u32) -> (f64, f64) {
    match ctx.node(node) {
        Node::Obj(id) => match ctx.c.value(id) {
            Value::Point { x, y } | Value::Vector { x, y } => (x, y),
            _ => (f64::NAN, f64::NAN),
        },
        _ => match ctx.full(node).val {
            Val::V(x, y) | Val::C(x, y) => (x, y),
            _ => (f64::NAN, f64::NAN),
        },
    }
}

/// The undefined image of every element of the list (`AlgoTranslate` with a
/// vector that is not defined): a defined list whose leaves are all
/// undefined, scalars included, its nested lists defined the same way.
fn undefined_elements<const M: bool>(
    ctx: &Ctx<'_, M>,
    node: u32,
    (start, len): (u32, u32),
) -> Option<(u32, u32)> {
    let lists = ctx.lists?;
    let root = node == ctx.e.root;
    let retain = !root && ctx.locals.is_none();
    let (previous_items, previous_len, previous_active) = kept_output(ctx, node);
    let out = lists.reserve(len)?;
    let mut pending = Vec::new();
    // (source, target, left) and the run of the previous output at the same place
    let mut current = (start, out, len, (0, previous_len));
    loop {
        let (source, target, left, (prior, prior_len)) = current;
        if left == 0 {
            let Some(next) = pending.pop() else {
                break;
            };
            current = next;
            continue;
        }
        if !lists.charge(if retain { 2 } else { 1 }) {
            return None;
        }
        current = (
            source + 1,
            target + 1,
            left - 1,
            (prior + 1, prior_len.saturating_sub(1)),
        );
        let slot = lists.read(ctx.c, source);
        let previous = (prior_len > 0).then(|| &previous_items[prior as usize]);
        if let Some((run, count)) = slot.run() {
            let dest = lists.reserve(count)?;
            lists.set(target, Slot::list(dest, count));
            pending.push(current);
            current = (
                run,
                dest,
                count,
                previous.and_then(Slot::run).unwrap_or((0, 0)),
            );
            continue;
        }
        lists.set(target, Slot::undefined(slot.kind));
    }
    // The retained output keeps its state: the next defined evaluation maps
    // it again, as the field of the reference does.
    if root || retain {
        lists.remember_transform(
            node,
            out,
            len,
            crate::expr::TransformActive {
                index: previous_active.and_then(|active| active.index),
                detached: previous_active.and_then(|active| active.detached.clone()),
            },
            root,
        );
    }
    Some((out, len))
}

#[cfg(test)]
mod tests;
