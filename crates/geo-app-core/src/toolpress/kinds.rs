// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Hits.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! What a tool takes where a click hits several objects. It asks for one kind
//! after the other (`addSelectedPoint`, `addSelectedConic`, ...), and only
//! among the objects of that kind for the one on top (`chooseGeo`).

use super::axes::{is_conic, linear, AxisHits};
use super::*;
use crate::tools::Cut;

fn point(kind: Kind) -> bool {
    kind == Kind::Point
}

fn segment(kind: Kind) -> bool {
    kind == Kind::Segment
}

fn vector(kind: Kind) -> bool {
    kind == Kind::Vector
}

fn function(kind: Kind) -> bool {
    kind == Kind::Function
}

fn polygon(kind: Kind) -> bool {
    kind == Kind::Polygon
}

fn curve(kind: Kind) -> bool {
    kind == Kind::Curve
}

fn implicit_curve(kind: Kind) -> bool {
    kind == Kind::ImplicitCurve
}

fn polyline(kind: Kind) -> bool {
    kind == Kind::PolyLine
}

impl App {
    /// The object that the tool takes of those under the pointer, by the
    /// order in which it asks for their kinds; `None` for the other tools,
    /// and where it takes none.
    pub(super) fn asked_for(
        &self,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
        top: Option<Id>,
    ) -> Option<Id> {
        let c = self.wb.construction();
        let tool = self.tool.tool();
        let picks = self.tool.picks();
        let kinds: &[fn(Kind) -> bool] = match tool {
            // these two ask for the top hits: a point stands before its conic
            Tool::Tangents | Tool::Polar if top.is_some_and(|id| hides_others(c.kind(id))) => &[],
            Tool::Tangents => &[is_conic, function, curve, implicit_curve, point, linear],
            Tool::Polar => &[is_conic, point, linear, vector],
            Tool::Parallel | Tool::Perpendicular => &[point, vector, linear, function],
            Tool::Midpoint => &[point, segment, is_conic, polygon],
            Tool::AngleFixed => &[point, segment],
            Tool::Compasses if picks.iter().all(|pick| point(pick.kind())) && picks.len() < 2 => {
                &[point, is_conic, segment]
            }
            _ => &[],
        };
        // a conic that is no circle ends the compasses
        let taken = |id| tool == Tool::Compasses && is_conic(c.kind(id));
        kinds.iter().find_map(|asked| {
            hit::pick(c, t, pos, reach, None, |id| {
                self.hittable(id)
                    && asked(c.kind(id))
                    && !self.is_picked(id)
                    && (self.accepts_tool_hit(id) || taken(id))
            })
        })
    }

    /// Picks what the tool takes beside `id` with the same click: a vector,
    /// which `polarLine` selects before the line, and a function, which
    /// `parallel` selects after it.
    pub(super) fn pick_beside(
        &mut self,
        id: Id,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
    ) {
        let c = self.wb.construction();
        let kind = c.kind(id);
        let asked = match self.tool.tool() {
            Tool::Polar if linear(kind) => vector,
            Tool::Parallel | Tool::Perpendicular if linear(kind) || vector(kind) => function,
            _ => return,
        };
        let beside = hit::pick(c, t, pos, reach, None, |id| {
            self.hittable(id)
                && asked(c.kind(id))
                && !self.is_picked(id)
                && self.accepts_tool_hit(id)
        });
        if let Some(id) = beside {
            let pick = self.pick_of(id);
            self.tool.add_pick(pick);
        }
    }

    pub(super) fn pick_of(&self, id: Id) -> Pick {
        let c = self.wb.construction();
        Pick::Object {
            label: c.label(id).to_owned(),
            kind: c.kind(id),
        }
    }

    /// The objects and the axes that a click hits, without the polygons when
    /// it hits anything else (`switchModeForRemovePolygons`), in the order
    /// of `Hits`: the outlines, then the insides, each as they are drawn.
    pub(super) fn click_hits(
        &self,
        t: &ViewTransform,
        pos: (f64, f64),
        seen: &AxisHits,
    ) -> Vec<Id> {
        if !seen.axes.is_empty() {
            return seen.others.iter().chain(&seen.axes).copied().collect();
        }
        let c = self.wb.construction();
        let mut hits = hit::hits(c, t, pos, &seen.reach, |id| {
            c.kind(id) != Kind::Text && self.hittable(id)
        });
        hits.extend(self.text_at(pos, None, |id| self.hittable(id)));
        if !hits.iter().all(|&id| polygon(c.kind(id))) {
            hits.retain(|&id| !polygon(c.kind(id)));
        }
        hits.sort_by_cached_key(|&id| {
            let inside = self.hit_inside(id, t, pos, &seen.reach);
            (inside, c.drawing_order(id))
        });
        hits
    }

    /// What the first click of the intersect tool selects among, in the order
    /// of its branches: of more than two hits one object of a kind, until it
    /// has two (`intersect`: `goodHits`).
    pub(super) fn cut_hits(&self, t: &ViewTransform, pos: (f64, f64), seen: &AxisHits) -> Vec<Id> {
        let c = self.wb.construction();
        let mut hits = self.click_hits(t, pos, seen);
        let crowded = hits.len() > 2;
        hits.retain(|&id| match cut_of(c.kind(id)) {
            Some(Cut::Implicit | Cut::Curve) => !crowded,
            cut => cut.is_some(),
        });
        // stable: within a kind as they are drawn
        hits.sort_by_key(|&id| cut_of(c.kind(id)));
        if crowded {
            hits.dedup_by_key(|id| cut_of(c.kind(*id)));
            hits.truncate(2);
        }
        hits
    }

    /// Whether the first object hit keeps the press of the midpoint tool or
    /// of the angle with given size from making a point
    /// (`switchModeForMousePressedND`).
    pub(super) fn keeps_from_placing(&self, first: Option<Id>) -> bool {
        let kind = first.map(|id| self.wb.construction().kind(id));
        match self.tool.tool() {
            Tool::Midpoint => {
                kind.is_some_and(|kind| segment(kind) || is_conic(kind) || polygon(kind))
            }
            Tool::AngleFixed => kind.is_some_and(|kind| segment(kind) || is_conic(kind)),
            _ => false,
        }
    }

    /// A click of the distance tool (`distance`): it picks a point, else a
    /// line, and with the line it finds what has a length of its own. Two
    /// picks give their distance, without them that length is shown. What
    /// the step did not take stays in the tool.
    pub(super) fn distance_click(
        &mut self,
        t: &ViewTransform,
        pos: (f64, f64),
        seen: &AxisHits,
    ) -> Outcome {
        let c = self.wb.construction();
        let hits = self.click_hits(t, pos, seen);
        let of = |asked: fn(Kind) -> bool| {
            hit::pick(c, t, pos, &seen.reach, None, |id| {
                hits.contains(&id) && asked(c.kind(id)) && !self.is_picked(id)
            })
        };
        if hits.is_empty() {
            return Outcome::Ignored;
        }
        // hit alone, a pick is given back
        let given_back = match hits[..] {
            [id] if self.is_picked(id) => Some(id),
            _ => None,
        };
        let kept = |pick: &&Pick| given_back.is_none_or(|id| pick.label() != c.label(id));
        let picks = self.tool.picks().iter().filter(kept).cloned();
        let (mut points, mut lines): (Vec<_>, Vec<_>) = picks.partition(|p| point(p.kind()));
        let mut measured = None;
        if let Some(id) = of(point).filter(|_| points.len() < 2) {
            points.push(self.pick_of(id));
        } else if !given_back.is_some_and(|id| point(c.kind(id))) {
            let mut axes = seen.axes.iter().filter(|&&axis| !self.is_picked(axis));
            let axis = match (axes.next(), axes.next()) {
                (Some(&axis), None) => Some(axis),
                _ => None,
            };
            let line = of(linear).or(axis).filter(|_| lines.len() < 2);
            lines.extend(line.map(|id| self.pick_of(id)));
            // a segment is measured again although it is picked as a line
            let mut segments = hits.iter().copied().filter(|&id| segment(c.kind(id)));
            measured = segments
                .next()
                .or_else(|| [is_conic, polygon, polyline].into_iter().find_map(of));
        }
        let by_length = measured.is_some_and(|id| segment(c.kind(id)));
        let pair = match (points.len(), lines.len()) {
            (2, _) => std::mem::take(&mut points),
            (1, 1) => points.drain(..).chain(lines.drain(..)).collect(),
            (_, 2) if !by_length => std::mem::take(&mut lines),
            _ => Vec::new(),
        };
        let left: Vec<Pick> = points.into_iter().chain(lines).collect();
        let at = t.screen_to_world(pos.0, pos.1);
        let mut outcome = if !pair.is_empty() {
            let is_taken = |label: &str| c.id(label).is_some();
            let mut outcome = self.tool.finish_rectangle(pair, &is_taken);
            crate::tools::measure::show_measured_names(c, &mut outcome);
            outcome
        } else if let Some(id) = measured {
            if polygon(c.kind(id)) {
                polygon_area(c, id, at, true)
            } else {
                crate::tools::measure::single_pick(c, Tool::Distance, id, at)
                    .unwrap_or(Outcome::Ignored)
            }
        } else if left != self.tool.picks() {
            self.tool.hold(left);
            let outcome = match given_back {
                Some(_) => Outcome::SelectionChanged,
                None => Outcome::Pending,
            };
            self.apply_outcome(outcome.clone());
            return outcome;
        } else {
            return Outcome::Ignored;
        };
        if !self.take_labels_for(&mut outcome) {
            return Outcome::Ignored;
        }
        self.tool.leave(left);
        self.apply_outcome(outcome.clone());
        if measured.is_some() {
            self.select_only(None);
        }
        outcome
    }
}
