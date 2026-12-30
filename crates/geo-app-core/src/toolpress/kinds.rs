// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! What each tool takes of the objects that a press hits, and where the
//! press makes a point. A tool asks for one kind after the other
//! (`addSelectedPoint`, `addSelectedConic`, ...) and takes the one on top of
//! that kind (`chooseGeo`); all of them look at the same list of hits.

use super::axes::{is_conic, linear};
use super::hits::{Hit, PressHits};
use super::new_points::is_a_path;
use super::*;
use crate::tools::cut_pair;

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

fn polyline(kind: Kind) -> bool {
    kind == Kind::PolyLine
}

/// `TestGeo.TRANSFORMABLE`, with the inequality that the kernel refuses.
fn transformable(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Locus
            | Kind::Number
            | Kind::Angle
            | Kind::Text
            | Kind::Boolean
            | Kind::Button
            | Kind::InputBox
            | Kind::PieChart
    )
}

/// What a click adds to the objects a tool has, or takes from them.
pub(super) struct Taken<'a> {
    app: &'a App,
    hits: Vec<Hit>,
    /// Nothing else is hit: a picked object is given back then.
    alone: bool,
    /// The lists of the selected objects (`getSelectedPointList`, ...).
    picked: Vec<(Id, Kind)>,
    /// What the click takes, in this order, or the one it gives back.
    pub(super) ids: Vec<Id>,
}

impl Taken<'_> {
    fn count(&self, asked: fn(Kind) -> bool) -> usize {
        self.picked.iter().filter(|(_, kind)| asked(*kind)).count()
    }

    /// `addToSelectionList`: whether an object of the kind was taken, while
    /// the tool has fewer than `max`, or given back.
    fn add(&mut self, max: usize, asked: fn(Kind) -> bool) -> bool {
        let mut found = self.hits.clone();
        found.retain(|hit| asked(hit.kind));
        if let (true, [only]) = (self.alone, &found[..]) {
            if let Some(at) = self.picked.iter().position(|(id, _)| *id == only.id) {
                self.picked.remove(at);
                self.ids.push(only.id);
                return true;
            }
        }
        found.retain(|hit| self.picked.iter().all(|(id, _)| *id != hit.id));
        let Some(id) = self.app.choose(&found) else {
            return false;
        };
        if self.count(asked) >= max {
            return false;
        }
        self.picked.push((id, self.app.wb.construction().kind(id)));
        self.ids.push(id);
        true
    }
}

impl App {
    /// The objects that the tool takes of `hits` (`switchModeForProcessMode`);
    /// `beside_new` where the press made a point that it hits too.
    pub(super) fn takes(&self, hits: &PressHits, beside_new: bool) -> Vec<Id> {
        let c = self.wb.construction();
        let tool = self.tool.tool();
        let picks = self.tool.picks();
        let ids = picks
            .iter()
            .filter_map(|pick| Some((c.id(pick.label())?, pick.kind())));
        let top = tool.is_transform()
            || matches!(
                tool,
                Tool::Relation | Tool::Tangents | Tool::Polar | Tool::Angle
            );
        let seen = match top {
            true => hits.top(),
            false => hits.list.clone(),
        };
        let mut s = Taken {
            app: self,
            alone: seen.len() == 1 && !beside_new,
            hits: seen,
            picked: ids.collect(),
            ids: Vec::new(),
        };
        match tool {
            Tool::Relation => {
                s.add(2, |_| true);
            }
            Tool::Midpoint => {
                if !s.add(2, point) && s.count(point) == 0 {
                    let _ = s.add(1, segment) || s.add(1, is_conic) || s.add(1, polygon);
                }
            }
            Tool::Bisector => {
                if !s.add(2, point) && s.count(point) == 0 {
                    s.add(1, segment);
                }
            }
            Tool::AngleFixed => {
                let _ = s.add(2, point) || s.add(1, segment);
            }
            Tool::AngleBisector => {
                let points = s.count(linear) == 0 && s.add(3, point);
                if !points && s.count(point) == 0 {
                    s.add(2, linear);
                }
            }
            Tool::Angle => {
                let mut found = false;
                if s.count(point) == 0 {
                    found = s.count(vector) == 0 && s.add(2, linear);
                    if s.count(linear) == 0 {
                        found = s.add(2, vector);
                    }
                }
                let _ = found || s.add(3, point) || s.add(1, polygon);
            }
            Tool::Parallel | Tool::Perpendicular => {
                if !s.add(1, point) {
                    if s.count(linear) == 0 {
                        s.add(1, vector);
                    }
                    if s.count(vector) == 0 {
                        s.add(1, linear);
                    }
                    if s.count(function) == 0 {
                        s.add(1, function);
                    }
                }
            }
            Tool::Parabola => {
                let _ = s.add(1, point) || s.add(1, linear);
            }
            Tool::Tangents => {
                let found = s.add(2, is_conic)
                    || s.add(1, function)
                    || s.add(1, |kind| kind == Kind::Curve)
                    || s.add(1, |kind| kind == Kind::ImplicitCurve)
                    || s.add(1, |kind| kind == Kind::List);
                if !found {
                    if s.count(linear) == 0 {
                        s.add(1, point);
                    }
                    if s.count(point) == 0 {
                        s.add(1, linear);
                    }
                }
            }
            Tool::Polar => {
                if !s.add(1, is_conic) {
                    if s.count(vector) == 0 {
                        s.add(1, vector);
                    }
                    if s.count(linear) == 0 {
                        s.add(1, point);
                    }
                    if s.count(point) == 0 {
                        s.add(1, linear);
                    }
                }
            }
            Tool::Compasses => {
                let radius = |kind| segment(kind) || is_conic(kind);
                if s.count(point) == 2 || s.count(radius) == 1 {
                    // the centre; a point of the radius can be it too
                    let points = hits.of(|hit| point(hit.kind));
                    s.ids.extend(self.choose(&points));
                }
                if s.ids.is_empty() && !s.add(2, point) && s.count(point) != 2 {
                    let _ = s.add(1, is_conic) || s.add(1, segment);
                }
            }
            Tool::VectorFromPoint => {
                let _ = s.add(1, point) || s.add(1, vector);
            }
            Tool::Area => {
                let _ = s.add(1, polygon) || s.add(1, is_conic);
            }
            Tool::Slope => {
                let _ = s.add(1, linear) || s.add(1, function);
            }
            Tool::Extremum | Tool::Roots => {
                // no vertex of a part of a conic
                s.hits.retain(|hit| self.accepts_tool_hit(hit.id));
                let _ = s.add(1, function) || s.add(1, is_conic) || s.add(1, linear);
            }
            Tool::Locus => {
                // the points and numbers that give one
                s.hits.retain(|hit| self.accepts_tool_hit(hit.id));
                let _ =
                    s.add(2, point) || s.add(1, |kind| matches!(kind, Kind::Number | Kind::Angle));
            }
            Tool::FitLine => {
                let _ = s.add(1, |kind| kind == Kind::List) || s.add(usize::MAX, point);
            }
            Tool::RigidPolygon | Tool::VectorPolygon if hits.has(Kind::Polygon) => {
                s.picked.clear();
                s.add(1, polygon);
            }
            Tool::Custom(_) => {
                s.hits.retain(|hit| self.accepts_tool_hit(hit.id));
                s.add(usize::MAX, |_| true);
            }
            _ if tool.is_transform() => self.takes_to_transform(&mut s),
            _ => {
                // the first vertex closes the chain
                let first = s.picked.first().map(|(id, _)| *id);
                let closes = first.filter(|&id| {
                    self.tool.closes_on(c.label(id)) && s.hits.iter().any(|hit| hit.id == id)
                });
                match closes {
                    Some(id) => s.ids.push(id),
                    None => {
                        s.add(usize::MAX, point);
                    }
                }
            }
        }
        s.ids
    }

    /// The object to transform (`selGeos() == 0`), then the mirror, the
    /// centre or the vector.
    fn takes_to_transform(&self, s: &mut Taken) {
        let tool = self.tool.tool();
        let first = match self.tool.has_group() {
            true => Some(Kind::List),
            false => s.picked.first().map(|(_, kind)| *kind),
        };
        let max = match (tool, first) {
            (_, None) => 1,
            // a line picked first is the mirror
            (Tool::ReflectLine, Some(kind)) => 1 + usize::from(linear(kind)),
            // a point picked first is the centre of another object
            (Tool::Rotate, Some(kind)) if point(kind) && !s.hits.iter().any(|h| point(h.kind)) => 2,
            _ => 0,
        };
        let asked = match tool {
            Tool::ReflectCircle => |kind| transformable(kind) && kind != Kind::Image,
            _ => transformable,
        };
        if max > 0 {
            // `addSelectedGeo` gets the hits that can be transformed alone
            let alone = s.alone;
            s.alone = s.hits.iter().filter(|hit| asked(hit.kind)).count() == 1;
            if s.add(max, asked) {
                return;
            }
            s.alone = alone;
        }
        // The object to transform is in none of the other lists.
        let listed = match tool {
            Tool::ReflectLine => first.is_some_and(linear),
            _ => self.tool.is_centered(),
        };
        if first.is_some() && !listed {
            s.picked.remove(0);
        }
        match tool {
            Tool::ReflectLine => s.add(1, linear),
            Tool::ReflectCircle => s.add(1, is_conic),
            Tool::Translate => s.add(1, vector) || s.add(2, point),
            _ => s.add(1, point),
        };
    }

    /// Whether the press makes a point (`switchModeForMousePressedND`, for
    /// the transformations `switchModeForMouseReleased`).
    pub(super) fn places_point(&self, hits: &PressHits) -> bool {
        let c = self.wb.construction();
        let tool = self.tool.tool();
        let picks = self.tool.picks();
        let has = |asked: fn(Kind) -> bool| picks.iter().any(|pick| asked(pick.kind()));
        if hits.has(Kind::Point) {
            return false;
        }
        let next = hits.list.first();
        let is = |asked: fn(Kind) -> bool| next.is_some_and(|hit| asked(hit.kind));
        match tool {
            Tool::Parallel | Tool::Perpendicular => {
                let path = |hit: &Hit| {
                    polygon(hit.kind) || is_a_path(c, hit.id) || c.reads_one_coordinate(hit.id)
                };
                next.is_none_or(|hit| has(linear) && path(hit))
            }
            Tool::Compasses => next.is_none() || has(is_conic) || has(segment),
            Tool::Midpoint => !(is(segment) || is(is_conic) || is(polygon)),
            Tool::AngleFixed => !(is(segment) || is(is_conic)),
            // the focus, where no line is hit first
            Tool::Parabola => !hits.first.is_some_and(|hit| linear(hit.kind)),
            Tool::RigidPolygon | Tool::VectorPolygon => !hits.has(Kind::Polygon),
            Tool::Angle => hits.list.iter().all(|hit| hit.kind == Kind::Image),
            Tool::Translate if !self.tool.takes_selection_rectangle() => {
                is(polygon) || next.is_none()
            }
            _ if tool.is_transform() => next.is_none(),
            Tool::Custom(_) => self.tool.accepts_new_point(),
            _ => new_points_on_objects(tool, picks),
        }
    }

    pub(super) fn is_picked(&self, id: Id) -> bool {
        let label = self.wb.construction().label(id);
        self.tool.picks().iter().any(|pick| pick.label() == label)
    }

    pub(super) fn pick_of(&self, id: Id) -> Pick {
        let c = self.wb.construction();
        Pick::Object {
            label: c.label(id).to_owned(),
            kind: c.kind(id),
        }
    }

    /// What the intersect tool selects among (`intersect`): of three hits no
    /// axis, of parallel lines the last, and of more than it can still take
    /// one object of a kind until there are two (`goodHits`).
    fn cut_hits(&self, hits: &PressHits) -> Vec<Hit> {
        let c = self.wb.construction();
        let mut list = hits.list.clone();
        if list.len() > 2 {
            list.retain(|hit| !hit.axis);
        }
        let slopes: Vec<_> = list.iter().map(|hit| slope_bits(c, hit.id)).collect();
        let mut at = 0;
        list.retain(|_| {
            at += 1;
            slopes[at - 1].is_none() || !slopes[at..].contains(&slopes[at - 1])
        });
        if list.len() + self.tool.picks().len() > 2 {
            let mut good = Vec::new();
            for asked in [linear, is_conic, function, polygon, polyline] {
                if good.len() < 2 {
                    good.extend(list.iter().copied().find(|hit| asked(hit.kind)));
                }
            }
            list = good;
        }
        list.retain(|hit| cut_of(hit.kind).is_some());
        // stable: within a kind as they are drawn
        list.sort_by_key(|hit| cut_of(hit.kind));
        list
    }

    /// The object that the intersect tool takes of `hits`, or the two it
    /// intersects: of what it has and what is hit the first pair in the
    /// order of the branches of `intersect`.
    pub(super) fn cuts_at(&self, hits: &PressHits) -> (Option<Id>, Option<(Id, Id)>) {
        let c = self.wb.construction();
        let list = self.cut_hits(hits);
        if let [only] = list[..] {
            if self.is_picked(only.id) {
                return (Some(only.id), None);
            }
        }
        let picks = self.tool.picks().iter();
        let mut all: Vec<Id> = picks.filter_map(|pick| c.id(pick.label())).collect();
        let had = all.len();
        for hit in list {
            if !all.contains(&hit.id) {
                all.push(hit.id);
            }
        }
        let kinds: Vec<Kind> = all.iter().map(|&id| c.kind(id)).collect();
        let pair = cut_pair(&kinds).map(|(a, b)| (all[a], all[b]));
        (all.get(had).copied(), pair)
    }

    /// A click of the distance tool (`distance`): it picks a point, else a
    /// line, and with the line it finds what has a length of its own. Two
    /// picks give their distance, without them that length is shown. What
    /// the step did not take stays in the tool.
    pub(super) fn distance_click(&mut self, hits: &PressHits, at: (f64, f64)) -> Outcome {
        if hits.list.is_empty() {
            return Outcome::Ignored;
        }
        let c = self.wb.construction();
        let of = |asked: fn(Kind) -> bool| {
            self.choose(&hits.of(|hit| asked(hit.kind) && !self.is_picked(hit.id)))
        };
        // hit alone, a pick is given back
        let given_back = match hits.list[..] {
            [only] if self.is_picked(only.id) => Some(only.id),
            _ => None,
        };
        let kept = |pick: &&Pick| given_back.is_none_or(|id| pick.label() != c.label(id));
        let picks = self.tool.picks().iter().filter(kept).cloned();
        let (mut points, mut lines): (Vec<_>, Vec<_>) = picks.partition(|p| point(p.kind()));
        let mut measured = None;
        if let Some(id) = of(point).filter(|_| points.len() < 2) {
            points.push(self.pick_of(id));
        } else if !given_back.is_some_and(|id| point(c.kind(id))) {
            let line = of(linear).filter(|_| lines.len() < 2);
            lines.extend(line.map(|id| self.pick_of(id)));
            // a segment is measured again although it is picked as a line
            measured = self
                .choose(&hits.of(|hit| segment(hit.kind)))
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

/// The bits of `GeoLine.getSlope`, by which `Hits.removeParallelLines`
/// tells the lines apart: a line drawn from right to left has the slope 0,
/// the x-axis -0.
fn slope_bits(c: &geo_kernel::Construction, id: Id) -> Option<u64> {
    let (a, b) = match c.value(id) {
        Value::Line { a, b, .. } | Value::Ray { a, b, .. } => (a, b),
        Value::Segment { x1, y1, x2, y2 } => (y1 - y2, x2 - x1),
        _ => return None,
    };
    let slope = if b.abs() <= geo_kernel::tol::STANDARD_PRECISION {
        f64::NAN
    } else {
        -a / b
    };
    Some(slope.to_bits())
}
