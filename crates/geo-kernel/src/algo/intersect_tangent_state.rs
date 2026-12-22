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
use crate::algo::arc::PartKey;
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

    pub(crate) fn same_algorithm(self, other: Self) -> bool {
        self.input == other.input && self.conic == other.conic && self.point == other.point
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TangentState {
    slots: Slots,
    initialized: bool,
    equal_lines: bool,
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

    /// The state of a locus's own copy of this algorithm when it starts to
    /// sample. A new copy finds its tangent points at the live position. If
    /// there are two different ones, both passes of
    /// `Construction.updateConstruction` exchange them if the first is off
    /// the live first tangent, and the algorithm fixes that order before the
    /// mover leaves (`tangentlocus-creation-004`). Otherwise the first sample
    /// with two points gives the natural order (`tangentlocus-creation-001`
    /// to `-003`, `tangentlocus-part-002` and `-003`).
    ///
    /// The reference makes the copy once and keeps its private state from
    /// one update of the locus to the next. Here each update takes a new
    /// copy, so that the samples do not depend on the number of updates
    /// (DIFFERENCES.md). Where a copy made earlier would know more than a new
    /// one, the live state stands in for it.
    pub(crate) fn locus_copy(&self, c: &Construction, d: TangentDef, continuous: bool) -> Self {
        let mut copy = Self::default();
        copy.refresh(c, d, continuous);
        // On the conic a new algorithm hides its second tangent and has no
        // order (`tangentlocus-incident-001`, `tangentlocus-creation-005`).
        // In the continuous mode the samples follow the last two points.
        if copy.equal_lines || continuous && !copy.slots.has_order() {
            return *self;
        }
        let line = self.values[0].and_then(|value| match value {
            Value::Line { a, b, c } => Some((a, b, c)),
            _ => None,
        });
        let mut set = [false; 2];
        for _ in 0..2 {
            if !copy.slots.starts_on(line) {
                copy.slots.exchange(&mut set);
            }
        }
        // compute again although the inputs are the same
        copy.source = None;
        copy.conic = None;
        copy.refresh(c, d, continuous);
        copy
    }

    pub(crate) fn refresh(&mut self, c: &Construction, d: TangentDef, continuous: bool) {
        let part = c.arc(d.conic);
        let outlying = c.allow_outlying_intersections(d.conic);
        let data = part
            .map(|part| part.conic)
            .or_else(|| c.conic(d.conic))
            .filter(|data| data.defined);
        let incident_path = d.point
            && part.is_none()
            && matches!(c.def(d.input), Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) if path == d.conic);
        let source = if incident_path {
            c.path_state(d.input)
                .filter(|p| p.is_defined())
                .map(|p| p.coords())
        } else if d.point {
            c.point(d.input).map(|(x, y)| (x, y, 1.0))
        } else {
            c.raw_carrier(d.input)
        };
        let same_conic = match (data, self.conic) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same(&b),
            _ => false,
        };
        let same_part = part.map(|part| (part.key(), outlying)) == self.part;
        if self.initialized && self.source == source && same_conic && same_part {
            return;
        }
        self.source = source;
        self.conic = data;
        self.part = part.map(|part| (part.key(), outlying));
        self.values = [None; 2];
        self.contacts = [None; 2];

        if let Some(data) = data.filter(|data| !data.ty.is_degenerate()) {
            let circle = lines::tangent_circle(c, d.conic)
                .map(|(x, y, r)| lines::CircleMatrix::new(x, y, r));
            // `isIntersectionPointIncident` of the part with the precision
            // the reference passes: a full conic takes every point.
            let incident = |p: (f64, f64), eps: f64| {
                part.is_none_or(|part| part_incident_with_precision(&part, outlying, p, eps))
            };
            let on_conic = incident_path
                || d.point
                    && c.point(d.input).is_some_and(|p| {
                        let on = if let Some(circle) = &circle {
                            circle.is_on(p.0, p.1, STANDARD_PRECISION)
                        } else {
                            data.on_full_conic(p, STANDARD_PRECISION)
                                || super::on_general_conic_by_construction(c, d.input, d.conic)
                        };
                        on && incident(p, STANDARD_PRECISION)
                    });
            if !self.initialized || !on_conic {
                let candidates = source.map_or([None; 2], |(x, y, _)| {
                    let g = match &circle {
                        Some(circle) => {
                            let g = if d.point {
                                circle.polar(x, y)
                            } else {
                                circle.diameter(y, -x)
                            };
                            return lines::tangent_candidates(g, circle);
                        }
                        None if d.point => conic_parts::polar(&data, (x, y)),
                        None => conic_parts::diameter(&data, y, -x),
                    };
                    super::raw_helper_candidates(g, &data)
                });
                // The helper intersection keeps the tangent points that lie
                // on the part (`pointLiesOnBothPaths`).
                let on_path = candidates.map(|p| p.is_some_and(|p| incident(p, MIN_PRECISION)));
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
                    let [a, b, z] = if incident_path && (circle.is_none() || weight != 1.0) {
                        conic_parts::polar_homogeneous(&data, (x, y, weight))
                    } else {
                        circle.map_or_else(
                            || conic_parts::polar(&data, (x, y)),
                            |circle| circle.polar(x, y).into(),
                        )
                    };
                    self.equal_lines |= !self.initialized;
                    let p = c.point(d.input);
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
