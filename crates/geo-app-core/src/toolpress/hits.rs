// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/HitDetector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/Hits.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/DefaultGeoPriorityComparator.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! What one press hits (`EuclidianView.setHits`): one list, looked for once,
//! from which the tool takes the kinds it asks for.
//!
//! - The square of the threshold around the pointer; for a finger the larger
//!   one only when the first meets nothing at all.
//! - The point whose label is hit, the outlines, then the insides, each as
//!   they are drawn, then the axes, which are no objects of the construction
//!   and are not hit with a picture.
//! - Of these the ones in the highest layer, and a list only where nothing
//!   else is hit.

use super::axes::is_conic;
use super::*;

/// One object of a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hit {
    pub(super) id: Id,
    pub(super) kind: Kind,
    /// Its inside is hit, not its outline (`getLastHitType`).
    pub(super) inside: bool,
    /// It is a coordinate axis.
    pub(super) axis: bool,
}

/// What a press hits, in the order of `Hits`.
#[derive(Clone, Debug)]
pub(super) struct PressHits {
    pub(super) list: Vec<Hit>,
    /// The first one, also where it is a polygon that went.
    pub(super) first: Option<Hit>,
    /// The square that hits them, without a second one.
    pub(super) reach: Reach,
    /// An object was too large to be looked at.
    pub(super) refused: bool,
}

impl PressHits {
    /// `Hits.removePolygons`: the polygons go when anything else is hit.
    fn remove_polygons(&mut self) {
        if self.list.iter().any(|hit| hit.kind != Kind::Polygon) {
            self.list.retain(|hit| hit.kind != Kind::Polygon);
        }
    }

    /// `Hits.getTopHits`: the points without the others, else the input
    /// boxes, the texts or the numbers.
    pub(super) fn top(&self) -> Vec<Hit> {
        let groups: [&[Kind]; 4] = [
            &[Kind::Point],
            &[Kind::InputBox],
            &[Kind::Text],
            &[Kind::Number, Kind::Angle],
        ];
        let only = |group: &&&[Kind]| self.list.iter().any(|hit| group.contains(&hit.kind));
        match groups.iter().find(only) {
            Some(group) => self.of(|hit| group.contains(&hit.kind)),
            None => self.list.clone(),
        }
    }

    /// The hits that `asked` allows.
    pub(super) fn of(&self, asked: impl Fn(&Hit) -> bool) -> Vec<Hit> {
        self.list.iter().copied().filter(asked).collect()
    }

    pub(super) fn has(&self, kind: Kind) -> bool {
        self.list.iter().any(|hit| hit.kind == kind)
    }

    /// The axes that are hit.
    pub(super) fn axes(&self) -> impl Iterator<Item = Id> + '_ {
        self.list.iter().filter(|hit| hit.axis).map(|hit| hit.id)
    }
}

/// The priority of the class of `id` (`GeoClass.getPriority`).
fn priority(c: &geo_kernel::Construction, id: Id) -> u8 {
    match c.kind(id) {
        Kind::ImplicitCurve => 60,
        Kind::FunctionNVar => 102,
        Kind::Number | Kind::Angle if c.def(id).is_free() => 130,
        _ => c.drawing_order(id).1,
    }
}

impl App {
    /// What a press at `pos` hits.
    pub(super) fn press_hits(
        &self,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
    ) -> PressHits {
        let near = self.hits_within(t, pos, reach, reach.threshold);
        match reach.retry {
            Some(retry) if near.list.is_empty() => {
                let far = self.hits_within(t, pos, reach, retry);
                let refused = near.refused || far.refused;
                PressHits { refused, ..far }
            }
            _ => near,
        }
    }

    /// What the active tool sees of a press at `pos`
    /// (`switchModeForRemovePolygons`).
    pub(super) fn tool_hits(&self, t: &ViewTransform, pos: (f64, f64), reach: &Reach) -> PressHits {
        let mut hits = self.press_hits(t, pos, reach);
        let kept = matches!(
            self.tool.tool(),
            Tool::Move
                | Tool::Point
                | Tool::ComplexNumber
                | Tool::PointOnObject
                | Tool::AttachDetach
        );
        if !kept {
            hits.remove_polygons();
        }
        hits
    }

    fn hits_within(
        &self,
        t: &ViewTransform,
        pos: (f64, f64),
        reach: &Reach,
        threshold: f64,
    ) -> PressHits {
        let c = self.wb.construction();
        let reach = Reach {
            threshold,
            retry: None,
            ..*reach
        };
        // GeoGebra shows no new list of values: here it is in nobody's way
        let shown = |id| !c.is_independent_list(id) || self.accepts_tool_hit(id);
        let hittable = |id| self.hittable(id) && self.wb.selection_allowed(id) && shown(id);
        let (found, refused) = hit::hits_with_type(c, t, pos, &reach, |id| {
            c.kind(id) != Kind::Text && hittable(id)
        });
        let hit = |id, how| {
            let kind = c.kind(id);
            let inside = match kind {
                Kind::Polygon
                | Kind::FunctionNVar
                | Kind::Text
                | Kind::List
                | Kind::Image
                | Kind::Boolean
                | Kind::Button
                | Kind::InputBox => true,
                _ => is_conic(kind) && how == hit::HitType::Filling,
            };
            Hit {
                id,
                kind,
                inside,
                axis: false,
            }
        };
        let mut list: Vec<Hit> = found.into_iter().map(|(id, how)| hit(id, how)).collect();
        let text = self.text_at(pos, None, hittable);
        list.extend(text.map(|id| hit(id, hit::HitType::Filling)));
        let layer = |hit: &Hit| match hit.axis {
            true => 0,
            false => c.drawing_style(hit.id).layer,
        };
        list.sort_by_cached_key(|hit| (hit.inside, layer(hit), priority(c, hit.id), hit.id));
        // The labels of the segments and vectors are painted elsewhere than
        // the reference has them: only that of a point counts.
        let label = self.label_at(pos);
        let label = label.filter(|&id| c.kind(id) == Kind::Point && hittable(id));
        if let Some(id) = label.filter(|&id| list.iter().all(|hit| hit.id != id)) {
            list.insert(0, hit(id, hit::HitType::Boundary));
        }
        if !list.iter().any(|hit| hit.kind == Kind::Image) {
            list.extend(self.axes_at(t, pos, threshold).into_iter().map(|id| Hit {
                id,
                kind: Kind::Line,
                inside: false,
                axis: true,
            }));
        }
        let top = list.iter().map(layer).max();
        list.retain(|hit| Some(layer(hit)) == top);
        if list.iter().any(|hit| hit.kind != Kind::List) {
            list.retain(|hit| hit.kind != Kind::List);
        }
        PressHits {
            first: list.first().copied(),
            list,
            reach,
            refused,
        }
    }

    /// The object taken of `hits`, all in one layer (`chooseGeo`): no axis
    /// beside anything else, a point, the segment made first, else what is
    /// drawn on top, an outline before an inside.
    pub(super) fn choose(&self, hits: &[Hit]) -> Option<Id> {
        let c = self.wb.construction();
        if let [only] = hits {
            return Some(only.id);
        }
        let hits = || hits.iter().filter(|hit| !hit.axis);
        let points: Vec<Id> = hits()
            .filter(|hit| hit.kind == Kind::Point)
            .map(|hit| hit.id)
            .collect();
        if !points.is_empty() {
            return Some(choose_point(c, &points));
        }
        let segments = hits().filter(|hit| hit.kind == Kind::Segment);
        segments.map(|hit| hit.id).min().or_else(|| {
            hits()
                .max_by_key(|hit| (!hit.inside, priority(c, hit.id), hit.id))
                .map(|hit| hit.id)
        })
    }
}
