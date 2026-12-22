// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTransformation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMirror.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The image of one element of a list under a transformation of the list:
//! a point, a vector, a segment, a line, a ray, a conic or a part of a
//! conic in place; a polygon, a polyline, a curve or a function as an
//! image of its object.

use super::super::leaf_image;
use crate::algo::conic_nd::{ConicData, ConicType};
use crate::algo::transform::{invert_point, Map};
use crate::algo::vector::stored_line;
use crate::expr::list::{ImageTransform, Slot};
use crate::kernel::{Construction, Kind, Value};

/// The class of the output for an element of kind `kind`: the reference
/// keeps the output object, so its class is the one the transformation
/// gives its source (`getResultTemplate`). Every transformation but a
/// translation and a mirror in a point makes a curve of a function; an
/// inversion also makes a circle of a line, an arc of a segment or a ray
/// and a curve of a polygon or a polyline.
pub(super) fn image_kind(to_curve: bool, invert: bool, kind: Kind) -> Kind {
    let curve = |kind| {
        if kind == Kind::Function {
            Kind::Curve
        } else {
            kind
        }
    };
    if invert {
        return match kind {
            Kind::Line => Kind::Circle,
            Kind::Segment | Kind::Ray => Kind::Arc,
            Kind::Polygon | Kind::PolyLine => Kind::Curve,
            other => curve(other),
        };
    }
    if to_curve {
        return curve(kind);
    }
    kind
}

/// The transformation as it maps one element.
pub(super) enum Step<'a> {
    /// A map of the plane; `flip` is the turn of the ends of a part by a
    /// stretch with a negative ratio (`AlgoShearOrStretch.swapOrientation`).
    Map { map: Map, flip: bool },
    /// The inversion in the circle `conic`.
    Invert(&'a ConicData),
}

impl Step<'_> {
    /// The link the image of a named object chains.
    fn link(&self) -> ImageTransform {
        match *self {
            Step::Map { map, .. } => ImageTransform::Affine(map),
            Step::Invert(k) => ImageTransform::Invert {
                center: (k.midpoint[0], k.midpoint[1]),
                radius: k.half_axes[0],
            },
        }
    }
}

/// The image of one element under the transformation.
pub(super) fn mapped(
    c: &Construction,
    slot: &Slot,
    to_curve: bool,
    invert: bool,
    step: &Step,
) -> Option<Slot> {
    if !slot.is_defined() {
        return Some(Slot::undefined(image_kind(to_curve, invert, slot.kind)));
    }
    match slot.kind {
        Kind::Point => point_image(slot, step),
        Kind::Vector => vector_image(slot, step),
        Kind::Segment => segment_image(slot, step),
        Kind::Line => line_image(slot, step),
        Kind::Ray => ray_image(slot, step),
        Kind::Circle | Kind::Conic => conic_image(c, slot, step),
        Kind::Arc | Kind::Sector => part_image(c, slot, step),
        Kind::Polygon | Kind::PolyLine | Kind::Curve | Kind::Function => {
            image_leaf(c, slot, to_curve, invert, step)
        }
        _ => None,
    }
}

fn point_image(slot: &Slot, step: &Step) -> Option<Slot> {
    let (x, y, z) = slot.value.point_coords()?;
    let (x, y, z) = match *step {
        Step::Map { map, .. } => map.homogeneous((x, y, z)),
        Step::Invert(k) => match k.ty {
            ConicType::Circle => {
                // an infinite point goes to the centre (`GeoPointND.mirror`)
                let (x, y) = if x.is_infinite() || (y / z).is_infinite() {
                    (k.midpoint[0], k.midpoint[1])
                } else {
                    invert_point((x / z, y / z), circle(k))?
                };
                (x, y, 1.0)
            }
            ConicType::ParallelLines => {
                let [a, b, c] = k.lines[0];
                Map::Line { a, b, c }.homogeneous((x, y, z))
            }
            // any other conic leaves the copy of the point alone
            _ => (x, y, z),
        },
    };
    // a complex number keeps its coordinate style
    let image = if z == 1.0 {
        Slot::coords(Kind::Point, x, y)
    } else {
        Slot::point(Value::homogeneous_point(x, y, z))
    };
    Some(image.with_complex(slot.complex))
}

fn vector_image(slot: &Slot, step: &Step) -> Option<Slot> {
    let Value::Vector { x, y } = slot.value else {
        return None;
    };
    // `GeoVector` is not `ConicMirrorable`: the inversion leaves it undefined
    let Step::Map { map, .. } = *step else {
        return None;
    };
    let (x, y) = map.vector(x, y);
    Some(Slot::coords(Kind::Vector, x, y))
}

fn segment_image(slot: &Slot, step: &Step) -> Option<Slot> {
    let Value::Segment { x1, y1, x2, y2 } = slot.value else {
        return None;
    };
    match *step {
        Step::Map { map, .. } => {
            let (x1, y1) = map.point(x1, y1);
            let (x2, y2) = map.point(x2, y2);
            ([x1, y1, x2, y2].iter().all(|v| v.is_finite()))
                .then(|| Slot::with_value(Kind::Segment, Value::Segment { x1, y1, x2, y2 }))
        }
        // `AlgoMirror.transformLimitedPath`: the arc of the image circle
        // between the images of the end points
        Step::Invert(k) => Some(part_slot(
            Kind::Arc,
            crate::algo::arc::inverted_segment(slot.value, k),
        )),
    }
}

fn line_image(slot: &Slot, step: &Step) -> Option<Slot> {
    let Value::Line { a, b, c } = slot.value else {
        return None;
    };
    match *step {
        Step::Map { map, .. } => map.raw_line(a, b, c).map(Slot::line),
        // `AlgoMirror.setOutGeo`: the line becomes the circle through the
        // mirror's centre, which the inversion maps
        Step::Invert(k) => {
            let mut data = ConicData::new();
            data.from_line([a, b, c], None);
            data.mirror_conic(k, true);
            Some(conic_slot(data))
        }
    }
}

fn ray_image(slot: &Slot, step: &Step) -> Option<Slot> {
    let Value::Ray { x, y, a, b, c } = slot.value else {
        return None;
    };
    match *step {
        Step::Map { map, .. } => {
            // the start point moves; the carrier is mapped like a line
            // (`GeoLine.translate`, `rotate`, `mirror`, `matrixTransform`)
            let (x, y) = map.point(x, y);
            let (a, b, c) = map.line(a, b, c);
            stored_line(a, b, c)?;
            (x.is_finite() && y.is_finite())
                .then(|| Slot::with_value(Kind::Ray, Value::Ray { x, y, a, b, c }))
        }
        Step::Invert(k) => Some(part_slot(
            Kind::Arc,
            crate::algo::arc::inverted_ray(slot.value, k),
        )),
    }
}

/// The centre and the radius of the circle of an inversion.
fn circle(k: &ConicData) -> (f64, f64, f64) {
    (k.midpoint[0], k.midpoint[1], k.half_axes[0])
}

/// `Session.typeOf` of a conic: a circle, a single point or a conic
/// without a finite half-axis is recorded as a circle.
fn conic_kind(data: &ConicData) -> Kind {
    if matches!(data.ty, ConicType::Circle | ConicType::SinglePoint)
        || !data.half_axes[0].is_finite()
    {
        Kind::Circle
    } else {
        Kind::Conic
    }
}

fn conic_slot(data: ConicData) -> Slot {
    let kind = conic_kind(&data);
    Slot::with_conic(data, kind, crate::algo::general_conic::value(kind, &data))
}

fn conic_image(c: &Construction, slot: &Slot, step: &Step) -> Option<Slot> {
    let mut data = slot.conic(c)?;
    match *step {
        Step::Map { map, .. } => crate::algo::general_conic::map_conic(&mut data, &map),
        Step::Invert(k) => {
            if !matches!(data.ty, ConicType::Circle | ConicType::SinglePoint) {
                // GeoConicND.getImplicitCoeff writes the symmetric terms
                // twice and supplies a 3 by 3 matrix.
                let [xx, yy, z, xy, x, y] = data.matrix;
                let p = [
                    vec![z, 2.0 * y, yy],
                    vec![2.0 * x, 2.0 * xy, 0.0],
                    vec![xx, 0.0, 0.0],
                ];
                let (cx, cy, r) = circle(k);
                let coefficients = (data.defined && r.is_finite())
                    .then(|| crate::expr::equation::implicit::invert(&p, cx, cy, r))
                    .flatten()
                    .filter(|p| {
                        p.iter()
                            .flatten()
                            .all(|coefficient| coefficient.is_finite())
                    });
                return Some(
                    coefficients
                        .map_or_else(|| Slot::undefined(Kind::ImplicitCurve), Slot::with_implicit),
                );
            }
            if !data.defined {
                return Some(Slot::undefined(conic_kind(&data)));
            }
            data.mirror_conic(k, false);
        }
    }
    Some(conic_slot(data))
}

/// The image of an arc or a sector under a dilation.
pub(in crate::expr::commands::geometry) fn dilated_part(
    c: &Construction,
    slot: &Slot,
    map: Map,
) -> Option<Slot> {
    part_image(c, slot, &Step::Map { map, flip: false })
}

fn part_image(c: &Construction, slot: &Slot, step: &Step) -> Option<Slot> {
    let s = slot.part().copied().or_else(|| c.arc(slot.object_id()?))?;
    match *step {
        // a map that preserves angles keeps the parameters
        // (`AlgoRotate`, `AlgoTranslate` and `AlgoMirror` at a point or a
        // line); the others read them from the images of the end points
        Step::Map { map, flip } => {
            let keeps = matches!(
                map,
                Map::Rotate { .. } | Map::Point { .. } | Map::Line { .. } | Map::Translate { .. }
            );
            Some(part_slot(
                slot.kind,
                crate::algo::arc::mapped_part(&s, &map, keeps, flip),
            ))
        }
        Step::Invert(k) => Some(part_slot(slot.kind, crate::algo::arc::inverted_part(&s, k))),
    }
}

/// A part with its value: its length or its area.
fn part_slot(kind: Kind, part: crate::algo::arc::ArcData) -> Slot {
    Slot::with_part(
        part,
        kind,
        crate::algo::arc::value(kind == Kind::Sector, &part),
    )
}

/// A polygon, a polyline, a curve or a function: the image of its object
/// under one more transformation of its list.
fn image_leaf(
    c: &Construction,
    slot: &Slot,
    to_curve: bool,
    invert: bool,
    step: &Step,
) -> Option<Slot> {
    let kind = image_kind(to_curve, invert, slot.kind);
    // `GeoCurveCartesianND.mirror` leaves the curve undefined at a conic
    // that is not a circle
    if matches!(step, Step::Invert(k) if k.ty != ConicType::Circle) {
        return Some(Slot::undefined(kind));
    }
    let Some(prior) = leaf_image(c, slot) else {
        return Some(Slot::undefined(kind));
    };
    if slot.kind == Kind::Function && kind == Kind::Function {
        let image = prior.then(step.link())?;
        return Some(if c.value(image.source) == Value::Function {
            Slot::of_image(image, Kind::Function, Value::Function)
        } else {
            Slot::undefined(Kind::Function)
        });
    }
    if kind == Kind::Curve && slot.kind != Kind::Curve {
        // the graph of a function over the view (`toGeoCurveCartesian`), or
        // the boundary of a polygon or a polyline (`setFromPolyLine`)
        let range = match prior.kind {
            Kind::Function => crate::algo::curve::function_graph_range(c, prior.source),
            _ => crate::algo::polygon::image_segments(c, &prior).map(|count| Value::Curve {
                start: 0.0,
                end: count as f64,
            }),
        };
        let image = prior.then(step.link())?;
        return Some(match range {
            Some(value @ Value::Curve { .. }) => Slot::of_image(image, Kind::Curve, value),
            _ => Slot::undefined(Kind::Curve),
        });
    }
    let image = prior.then(step.link())?;
    let value = match slot.kind {
        Kind::Polygon | Kind::PolyLine => crate::algo::polygon::image_value(c, slot.kind, &image),
        _ => slot.value,
    };
    Some(Slot::of_image(
        image,
        if matches!(slot.kind, Kind::Polygon | Kind::PolyLine) {
            slot.kind
        } else {
            Kind::Curve
        },
        value,
    ))
}
