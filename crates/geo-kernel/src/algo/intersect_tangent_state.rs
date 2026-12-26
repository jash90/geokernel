//! Private line/conic intersection used by each tangent construction.

// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentPointND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentLineND.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::conics::part_incident_with_precision;
use super::line_conic_state::Slots;
use super::Pt;
use crate::algo::arc::{ArcData, PartKey};
use crate::algo::conic_nd::{ConicData, ConicType};
use crate::algo::conic_parts::{self, ConicPartDef};
use crate::algo::line_value;
use crate::algo::lines::{self, LineDef};
use crate::algo::path::PathDef;
use crate::kernel::{Construction, Def, Id, Value};
use crate::tol::{MIN_PRECISION, STANDARD_PRECISION};

type Line = (f64, f64, f64);

#[derive(Clone, Copy, Debug)]
pub(crate) struct TangentDef {
    pub(crate) input: Id,
    pub(crate) conic: Id,
    pub(crate) which: u8,
    point: bool,
}

impl TangentDef {
    pub(crate) fn of(def: Def) -> Option<Self> {
        let (input, conic, which, point) = match def {
            Def::Lines(LineDef::TangentPoint {
                point,
                circle,
                which,
            }) => (point, circle, which, true),
            Def::ConicPart(ConicPartDef::TangentPoint {
                point,
                conic,
                which,
            }) => (point, conic, which, true),
            Def::Lines(LineDef::TangentLine {
                line,
                circle,
                which,
            }) => (line, circle, which, false),
            Def::ConicPart(ConicPartDef::TangentLine { line, conic, which }) => {
                (line, conic, which, false)
            }
            _ => return None,
        };
        Some(Self {
            input,
            conic,
            which,
            point,
        })
    }

    /// Whether the tangent is taken at a path point of its own conic, which
    /// is incident by construction. An arc is left out.
    pub(crate) fn at_path_point(self, c: &Construction) -> bool {
        self.point
            && c.arc(self.conic).is_none()
            && matches!(c.def(self.input), Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) if path == self.conic)
    }

    pub(crate) fn same_algorithm(self, other: Self) -> bool {
        self.input == other.input && self.conic == other.conic && self.point == other.point
    }
}

fn same_conic(a: Option<ConicData>, b: Option<ConicData>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same(&b),
        _ => false,
    }
}

/// What a pair reads: its point or line and its conic, here or where they
/// were before a new definition.
#[derive(Clone, Copy)]
pub(crate) struct TangentInputs {
    source: Option<Line>,
    point: Pt,
    at_path_point: bool,
    /// Whether the point is on the conic by construction, or `None` when the
    /// construction tells.
    by_construction: Option<bool>,
    part: Option<ArcData>,
    outlying: bool,
    conic: Option<ConicData>,
    circle: Option<(f64, f64, f64)>,
}

impl TangentInputs {
    fn of(c: &Construction, d: TangentDef) -> Self {
        let at_path_point = d.at_path_point(c);
        let point = c.point(d.input).filter(|_| d.point);
        let source = if at_path_point {
            c.path_state(d.input)
                .filter(|p| p.is_defined())
                .map(|p| p.coords())
        } else if d.point {
            point.map(|(x, y)| (x, y, 1.0))
        } else {
            c.raw_carrier(d.input)
        };
        let part = c.arc(d.conic);
        Self {
            source,
            point,
            at_path_point,
            by_construction: None,
            part,
            outlying: c.allow_outlying_intersections(d.conic),
            conic: part
                .map(|part| part.conic)
                .or_else(|| c.conic(d.conic))
                .filter(|data| data.defined),
            circle: lines::tangent_circle(c, d.conic),
        }
    }

    /// The same for a construction that changes next.
    pub(crate) fn kept(c: &Construction, d: TangentDef) -> Self {
        let on = d.point && super::on_general_conic_by_construction(c, d.input, d.conic);
        Self {
            by_construction: Some(on),
            ..Self::of(c, d)
        }
    }

    /// The point or line of `self` with the conic of `other`.
    fn with_conic_of(self, other: Self) -> Self {
        Self {
            source: self.source,
            point: self.point,
            at_path_point: self.at_path_point,
            by_construction: self.by_construction,
            ..other
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TangentState {
    slots: Slots,
    initialized: bool,
    equal_lines: bool,
    /// The last polar or diameter, which the reference keeps as an object.
    helper_line: Option<[f64; 3]>,
    source: Option<Line>,
    conic: Option<ConicData>,
    /// The arc or sector that is the conic, and whether it allows outlying
    /// intersections: the tangent point then has to lie on the part
    /// (`AlgoTangentPoint.isIntersectionPointIncident`).
    part: Option<(PartKey, bool)>,
    values: [Option<Value>; 2],
    contacts: [Pt; 2],
}

impl TangentState {
    pub(crate) fn same_branch(self, other: Self) -> bool {
        self.equal_lines == other.equal_lines && self.slots.same_order(other.slots)
    }

    pub(crate) fn settled_since(self, before: Self) -> bool {
        self.slots.settled_since(before.slots)
    }

    pub(crate) fn restore(&mut self, c: &Construction, d: TangentDef) {
        let saved = self.slots;
        self.slots = saved.before_restore();
        self.source = None;
        self.conic = None;
        self.values = [None; 2];
        self.contacts = [None; 2];
        self.refresh(c, d, false);
        self.slots.after_restore(saved);
    }

    /// Whether both pairs are taken at the same place.
    pub(crate) fn same_place(&self, other: &Self) -> bool {
        self.initialized
            && other.initialized
            && self.source == other.source
            && self.part == other.part
            && same_conic(self.conic, other.conic)
    }

    /// Exchanges the two tangent points when only that of the other tangent is
    /// on `line`, the tangent `d` as it was saved (`initForNearToRelationship`).
    pub(crate) fn put_on(&mut self, d: TangentDef, line: Value) {
        let Value::Line { a, b, c } = line else {
            return;
        };
        let on = |p: Pt| p.is_some_and(|(x, y)| lines::is_on_line((a, b, c), x, y, MIN_PRECISION));
        let own = usize::from(d.which);
        if self.contacts[own].is_some() && !on(self.contacts[own]) && on(self.contacts[1 - own]) {
            self.slots.exchange();
            self.contacts.swap(0, 1);
            self.values.swap(0, 1);
        }
    }

    /// The pair `d` of `c` after reading a file, in which one of its tangents
    /// is `line`. Every object is made with its saved place, so the pair first
    /// has the point or line and the conic of `made` where they have one, and
    /// moves from there (`Construction.updateConstruction`).
    pub(crate) fn read(
        c: &Construction,
        d: TangentDef,
        made: [Option<TangentInputs>; 2],
        line: Value,
        continuous: bool,
    ) -> Self {
        let mut state = Self::default();
        let here = TangentInputs::of(c, d);
        let [input, conic] = made.map(|made| made.unwrap_or(here));
        state.refresh_with(c, d, input.with_conic_of(conic), None, continuous);
        state.near_to(d, line);
        state.read_again(c, d, line, continuous);
        state
    }

    /// Updates the pair after `near_to`, as a part of reading a file.
    pub(crate) fn read_again(
        &mut self,
        c: &Construction,
        d: TangentDef,
        line: Value,
        continuous: bool,
    ) {
        self.refresh_with(c, d, TangentInputs::of(c, d), Some(line), continuous);
    }

    /// Exchanges the two tangent points when that of the tangent `d` is not on
    /// `line`, its saved place (`AlgoTangentPoint.initForNearToRelationship`).
    pub(crate) fn near_to(&mut self, d: TangentDef, line: Value) {
        let on = match (line, self.contacts[usize::from(d.which)]) {
            (Value::Line { a, b, c }, Some((x, y))) => {
                lines::is_on_line((a, b, c), x, y, MIN_PRECISION)
            }
            _ => false,
        };
        if on {
            return;
        }
        self.slots.reset_permutation();
        // An undefined point does not take the place of the other.
        if self.contacts[usize::from(1 - d.which)].is_some() {
            self.slots.exchange();
            self.contacts.swap(0, 1);
        }
    }

    pub(crate) fn refresh(&mut self, c: &Construction, d: TangentDef, continuous: bool) {
        self.refresh_with(c, d, TangentInputs::of(c, d), None, continuous);
    }

    /// Whether the next update of the pair decides its order.
    pub(crate) fn is_open(&self) -> bool {
        self.slots.is_open()
    }

    /// Another update of the unchanged pair, of its helper intersection too
    /// when the cascade comes over the `conic`.
    pub(crate) fn repeat(&mut self, c: &Construction, d: TangentDef, conic: bool) {
        for _ in 0..=usize::from(conic) {
            self.source = None;
            self.refresh(c, d, c.continuous());
        }
    }

    /// Updates the pair with `inputs`, and with `line` as a part of reading a
    /// file.
    fn refresh_with(
        &mut self,
        c: &Construction,
        d: TangentDef,
        inputs: TangentInputs,
        line: Option<Value>,
        continuous: bool,
    ) {
        let TangentInputs {
            source,
            point,
            at_path_point,
            by_construction,
            part,
            outlying,
            conic: data,
            circle,
        } = inputs;
        let same_conic = same_conic(data, self.conic);
        let same_part = part.map(|part| (part.key(), outlying)) == self.part;
        if self.initialized && self.source == source && same_conic && same_part && line.is_none() {
            return;
        }
        self.source = source;
        self.conic = data;
        self.part = part.map(|part| (part.key(), outlying));
        self.values = [None; 2];
        self.contacts = [None; 2];

        // An undefined conic updates its child, the helper intersection, but
        // not as a part of reading a file.
        if data.is_none() && self.helper_line.is_some() && !same_conic && line.is_none() {
            self.slots
                .update([None; 2], [false; 2], [false; 2], continuous);
        }
        if let Some(data) = data.filter(|data| !data.ty.is_degenerate()) {
            let circle = circle.map(|(x, y, r)| lines::CircleMatrix::new(x, y, r));
            // `isIntersectionPointIncident` of the part with the precision
            // the reference passes: a full conic takes every point.
            let incident = |p: (f64, f64), eps: f64| {
                part.is_none_or(|part| part_incident_with_precision(&part, outlying, p, eps))
            };
            let on_conic = at_path_point
                || point.is_some_and(|p| {
                    let on = if let Some(circle) = &circle {
                        circle.is_on(p.0, p.1, STANDARD_PRECISION)
                    } else {
                        data.on_full_conic(p, STANDARD_PRECISION)
                            || by_construction.unwrap_or_else(|| {
                                super::on_general_conic_by_construction(c, d.input, d.conic)
                            })
                    };
                    on && incident(p, STANDARD_PRECISION)
                });
            // The points of the helper intersection, and which of them lie on
            // the part (`pointLiesOnBothPaths`).
            let intersect = |line: Option<[f64; 3]>| {
                let candidates = line.map_or([None; 2], |g| match &circle {
                    Some(circle) => lines::tangent_candidates(g.into(), circle),
                    None => super::raw_helper_candidates(g, &data),
                });
                let on_path = candidates.map(|p| p.is_some_and(|p| incident(p, MIN_PRECISION)));
                (candidates, on_path)
            };
            // The helper intersection is a child of the conic too, so a
            // changed conic updates it before the tangents move its line.
            if line.is_some() {
                self.slots.reset_permutation();
            }
            if self.helper_line.is_some() && (line.is_some() || !(same_conic && same_part)) {
                let (candidates, on_path) = intersect(self.helper_line);
                self.contacts = self
                    .slots
                    .update(candidates, on_path, [false; 2], continuous);
            }
            if let Some(line) = line {
                self.near_to(d, line);
            }
            self.helper_line = source.map(|(x, y, _)| match &circle {
                Some(circle) if d.point => circle.polar(x, y).into(),
                Some(circle) => circle.diameter(y, -x).into(),
                None if d.point => conic_parts::polar(&data, (x, y)),
                None => conic_parts::diameter(&data, y, -x),
            });
            if !self.initialized || !on_conic {
                let (candidates, on_path) = intersect(self.helper_line);
                if !self.initialized {
                    self.slots
                        .update(candidates, on_path, [false; 2], continuous);
                }
                if !on_conic {
                    self.contacts = self
                        .slots
                        .update(candidates, on_path, [false; 2], continuous);
                    self.equal_lines = false;
                }
            }
            if let Some((x, y, weight)) = source {
                if on_conic {
                    // AlgoPointOnPath registers incidence. GeoGebra reads
                    // the homogeneous polar even when the path parameter
                    // makes a quadratic point-on-conic test overflow.
                    let [a, b, z] = if at_path_point && (circle.is_none() || weight != 1.0) {
                        conic_parts::polar_homogeneous(&data, (x, y, weight))
                    } else {
                        circle.map_or_else(
                            || conic_parts::polar(&data, (x, y)),
                            |circle| circle.polar(x, y).into(),
                        )
                    };
                    self.equal_lines |= !self.initialized;
                    let p = point;
                    self.contacts = [p, if self.equal_lines { None } else { p }];
                    self.slots.replace_current(self.contacts);
                    let tangent = line_value(a, b, z);
                    self.values = [tangent, if self.equal_lines { None } else { tangent }];
                } else if d.point {
                    self.values = self
                        .contacts
                        .map(|p| p.and_then(|(u, v)| line_value(y - v, u - x, x * v - y * u)));
                } else {
                    let line = |p: Pt| p.and_then(|(u, v)| line_value(x, y, -(u * x + v * y)));
                    self.values = if data.ty == ConicType::Parabola {
                        [line(self.contacts[1].or(self.contacts[0])), None]
                    } else {
                        self.contacts.map(line)
                    };
                }
            }
        }
        self.initialized = true;
    }

    pub(crate) fn value(&self, d: TangentDef) -> Option<Value> {
        self.values[usize::from(d.which)]
    }

    pub(crate) fn contact(&self, d: TangentDef) -> Pt {
        self.contacts[usize::from(d.which)]
    }
}
