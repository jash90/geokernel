// Translated from AlgoLocusList.java at GeoGebra commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{locus_from_points, LocusData, LocusPoint, PathTrace, MIN_STEPS};
use crate::algo::path::{self, list_order, Geom};
use crate::expr::{carrier_deadline, charge_carrier, reserve_work};
use crate::{Construction, Id};
use std::sync::Arc;

pub(super) struct TracePath {
    root: Id,
    members: Vec<usize>,
    order: Option<list_order::Order>,
}

impl TracePath {
    pub(super) fn new(root: Id) -> Self {
        Self {
            root,
            members: Vec::new(),
            order: None,
        }
    }

    pub(super) fn object(&self) -> Option<Id> {
        self.members.is_empty().then_some(self.root)
    }

    pub(super) fn geometry<'a>(&'a self, c: &'a Construction) -> Geom<'a> {
        let mut g = path::geom(c, self.root);
        let deadline = carrier_deadline();
        for &index in &self.members {
            let Geom::List { list, depth, .. } = g else {
                return Geom::Undefined;
            };
            let Some(member) = list
                .get(index)
                .and_then(|e| path::list_element_path(c, list, index, e, depth, deadline))
            else {
                return Geom::Undefined;
            };
            g = member;
        }
        if let Geom::List { order, .. } = &mut g {
            *order = self.order.as_ref().or(*order);
        }
        g
    }
}

pub(super) fn record(
    c: &mut Construction,
    trace: &mut PathTrace<'_>,
    path: TracePath,
) -> LocusData {
    let mut points = Vec::new();
    let creating = trace.owner.0 == c.defs.len();
    if members(
        c,
        trace,
        &path,
        crate::expr::MAX_DEPTH,
        creating,
        &mut points,
    )
    .is_none()
    {
        return LocusData::default();
    }
    if creating {
        place(c, &path, trace);
        c.install_locus_list_driver(trace.p, trace.owner, trace.state);
    }
    locus_from_points(points)
}

fn place(c: &Construction, path: &TracePath, trace: &mut PathTrace<'_>) {
    let (x, y, z) = trace.state.coords();
    trace.state.set_coords_hom(&path.geometry(c), x, y, z);
}

fn members(
    c: &mut Construction,
    trace: &mut PathTrace<'_>,
    parent: &TracePath,
    depth: u32,
    creating: bool,
    points: &mut Vec<LocusPoint>,
) -> Option<()> {
    let depth = depth.checked_sub(1)?;
    let Geom::List { list, .. } = parent.geometry(c) else {
        return None;
    };
    let len = list.len();
    let steps = (MIN_STEPS / len.max(1) + 1).max(16);
    let deadline = carrier_deadline();
    for index in 0..len {
        if !charge_carrier(deadline) {
            return None;
        }
        trace.part += 1;
        let Geom::List { list, .. } = parent.geometry(c) else {
            return None;
        };
        let mut member = match list.object(index) {
            Some(id) => TracePath::new(id),
            None => {
                let mut members = parent.members.clone();
                members.push(index);
                TracePath {
                    root: parent.root,
                    members,
                    order: None,
                }
            }
        };
        if let Geom::List { list, .. } = member.geometry(c) {
            if let Some(id) = member.object() {
                c.track_locus_list_path(id, trace.owner);
            } else {
                member.order = list_order::ordered_loop(c, list);
            }
            if matches!(member.geometry(c), Geom::List { order: None, .. }) {
                members(c, trace, &member, depth, creating, points)?;
                if creating {
                    place(c, &member, trace);
                }
                continue;
            }
        }
        if !member.geometry(c).is_defined() {
            continue;
        }
        if !reserve_work(trace.chain.len() as u64) {
            return None;
        }
        let mut data = trace.sample(c, &member, steps);
        if creating {
            place(c, &member, trace);
        }
        let piece = Arc::make_mut(&mut data.points);
        if let Some(first) = piece.first_mut() {
            first.line_to = false;
        }
        points.append(piece);
    }
    Some(())
}
