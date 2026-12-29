// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIf.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoListElement.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Numbers and angles that copy another one. `GeoNumeric.copy` and
//! `GeoAngle.copy` hand on `isDrawable`, so a reference, an element of a
//! list and a branch of `If` are drawable when the object they copy is.

use super::eval::{Ctx, Env, Lists};
use super::{entry, IfMode, ListOp, Node, Ty, NONE};
use crate::algo::measure::MeasureDef;
use crate::algo::polygon::PolygonDef;
use crate::kernel::angle::AngleSource;
use crate::kernel::{Construction, Def, Id};

/// How many copies of copies are followed.
const MAX_COPIES: u32 = 64;

/// Whether `id` copies a drawable number or angle. `slider` tells whether
/// a number or an angle counts as a drawn slider.
pub(crate) fn copies_drawable(c: &Construction, id: Id, slider: &dyn Fn(Id) -> bool) -> bool {
    copies(c, id, slider, MAX_COPIES)
}

fn copies(c: &Construction, id: Id, slider: &dyn Fn(Id) -> bool, left: u32) -> bool {
    if left == 0 {
        return false;
    }
    match c.def(id) {
        Def::AngleObject(d) => match d.source {
            AngleSource::Copy(source) => is_drawable(c, source, slider, left - 1),
            _ => false,
        },
        Def::Expr(d) if d.kind().is_number() => {
            let e = entry(c, d);
            let lists = Lists::new(Vec::new());
            let ctx = Ctx::<true> {
                lists: Some(&lists),
                meter: Some(&lists),
                ..Ctx::new(c, e, &Env::None)
            };
            node_is_drawable(&ctx, e.root, slider, left - 1).unwrap_or(false) && !lists.over()
        }
        _ => false,
    }
}

/// `GeoNumeric.isDrawable`, the field, of a source.
fn is_drawable(c: &Construction, id: Id, slider: &dyn Fn(Id) -> bool, left: u32) -> bool {
    makes_angle(c.def(id)) || slider(id) || copies(c, id, slider, left)
}

/// Whether the definition is an `AlgoAngle`, whose angle is drawable at once
/// (`AlgoAngle.newGeoAngle`).
fn makes_angle(def: Def) -> bool {
    match def {
        Def::AngleObject(d) => !matches!(
            d.source,
            AngleSource::Free(_) | AngleSource::Numeric(_) | AngleSource::Copy(_)
        ),
        Def::Measure(MeasureDef::Angle(..)) | Def::Polygon(PolygonDef::Angle { .. }) => true,
        _ => false,
    }
}

fn node_is_drawable(
    ctx: &Ctx<'_, true>,
    node: u32,
    slider: &dyn Fn(Id) -> bool,
    left: u32,
) -> Option<bool> {
    let drawable = |id| is_drawable(ctx.c, id, slider, left);
    match ctx.node(node) {
        Node::Obj(id) | Node::ItemObject(id) => Some(drawable(id)),
        Node::Cmd(def, _) => Some(makes_angle(def)),
        Node::ListOp(
            op @ (ListOp::Element(_) | ListOp::ObjectIndex(_) | ListOp::Index),
            list,
            index,
        ) => {
            let lists = ctx.lists?;
            let mark = lists.len();
            let index = ctx.full_number(index);
            lists.truncate(mark);
            let (start, len) = ctx.list(list)?;
            if len == 0 {
                return None;
            }
            // `AlgoListElement` copies the first element of a nested list and
            // of a list too short for the index.
            let nested = matches!(ctx.node(list), Node::ListOp(ListOp::ElementRow, ..));
            let offset = op
                .element_offset(index, len)
                .and_then(|offset| u32::try_from(offset).ok())
                .filter(|&offset| !nested && offset < len)
                .unwrap_or(0);
            let slot = lists.read(ctx.c, start + offset);
            Some(slot.object_id().map_or(slot.draws_angle(), drawable))
        }
        Node::If(IfMode::Algo, _, then, rest) => {
            // The angle taken over brings its drawing with it (`AlgoIf.setResult`).
            let taken = ctx.if_alternative(node)?;
            let drawn = match ctx.node(taken) {
                Node::Obj(id) => makes_angle(ctx.c.def(id)),
                Node::Cmd(def, _) => makes_angle(def),
                _ => false,
            };
            Some(drawn || node_is_drawable(ctx, copied_alternative(ctx, then, rest), slider, left)?)
        }
        _ => Some(false),
    }
}

/// `GeoList.getGenericElement`: the last alternative of an `If` up to the
/// first one that the result so far cannot be assigned to.
fn copied_alternative(ctx: &Ctx<'_, true>, first: u32, mut next: u32) -> u32 {
    let mut result = first;
    while next != NONE {
        let (branch, rest) = match ctx.node(next) {
            Node::If(IfMode::AlgoNext, _, branch, rest) => (branch, rest),
            _ => (next, NONE),
        };
        let [from, to] = [result, branch].map(|node| ctx.e.tys[node as usize]);
        match (from, to) {
            (Ty::Num(1), Ty::Num(_)) => {}
            (Ty::Bool | Ty::Num(_), Ty::Num(angle)) if angle != 1 => {}
            _ => break,
        }
        result = branch;
        next = rest;
    }
    result
}
