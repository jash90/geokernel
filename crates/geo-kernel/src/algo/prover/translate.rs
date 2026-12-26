// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/Prover.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/ProverBotanasMethod.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreCollinear.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreParallel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoArePerpendicular.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreConcurrent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreConcyclic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoAreEqual.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoIsOnPath.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoIsTangent.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/adapters/PointOnPathAdapter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/adapters/OrthoLinePointLineAdapter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/adapters/BotanaCircleThreePoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLinePointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLines.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectLineConic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectSingle.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntersectConics.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoParabolaPointLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoEllipseHyperbolaFociPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/adapters/IntersectConicsAdapter.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoCirclePointRadius.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLineBisector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTangentPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/SymbolicParameters.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/polynomial/PPolynomial.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Polynomial equations of a construction and of a statement.
//!
//! A point has two coordinate variables; a line or segment is represented
//! by two points on it, a circle by its centre and a point on it. Each
//! construction step adds the equations its object satisfies. The free
//! variables are the coordinates of the free points and the first
//! coordinate of a point on a path; all others are eliminated.

use std::collections::{BTreeMap, BTreeSet};

use super::formula::{Difference, Formula};
use super::groebner;
use super::poly::{Order, Poly, MAX_VARS};
use super::{Budget, Outcome};
use crate::algo::analysis::AnalysisDef;
use crate::algo::conic::ConicDef;
use crate::algo::conic_nd::ConicType;
use crate::algo::conic_parts::ConicPartDef;
use crate::algo::general_conic::GeneralConicDef;
use crate::algo::intersect::pair::Output;
use crate::algo::lines::LineDef;
use crate::algo::path::PathDef;
use crate::algo::point::PointDef;
use crate::algo::polygon::PolygonDef;
use crate::algo::predicate::PredicateDef;
use crate::algo::transform::TransformDef;
use crate::algo::vector::VectorDef;
use crate::expr::{Bin, Node, Operand};
use crate::kernel::{Construction, Def, Id, Kind, Value};

/// The largest number of objects a proof translates.
const MAX_OBJECTS: usize = 64;
/// The work allowance for reading one formula.
const FORMULA_WORK: u64 = 1_000_000;

/// Each cached output occupies one entry in each of two maps. A full
/// construction rebuild therefore drops at most twice this many entries.
const MAX_CACHED_INTERSECTIONS: usize = 4096;

#[derive(Clone, Copy)]
enum IntersectionConstraint {
    /// Translated with the equations of the conic, not those of a circle.
    General,
    None,
    DistinctOutput(Id),
    ExcludedPoint(Id),
    MissingEquation,
}

/// The intersection adapter caches one translation per output. Object IDs
/// stand for symbolic points across proofs, whose variable indices are local.
#[derive(Default)]
pub(crate) struct IntersectionTranslations {
    constraints: BTreeMap<Id, (usize, IntersectionConstraint)>,
    order: BTreeMap<usize, Id>,
    /// Outputs created after the proof are still unlabelled during replay.
    pub(crate) replay_rank: Option<usize>,
}

impl IntersectionTranslations {
    pub(crate) fn checkpoint(&self) -> usize {
        self.order
            .last_key_value()
            .map_or(0, |(&index, _)| index + 1)
    }

    pub(crate) fn truncate(&mut self, checkpoint: usize) {
        if checkpoint < self.checkpoint() {
            for id in self.order.split_off(&checkpoint).into_values() {
                self.constraints.remove(&id);
            }
        }
    }

    fn insert(&mut self, id: Id, constraint: IntersectionConstraint) -> Option<()> {
        if self.constraints.len() >= MAX_CACHED_INTERSECTIONS {
            return None;
        }
        let index = self.checkpoint();
        self.order.insert(index, id);
        self.constraints.insert(id, (index, constraint));
        Some(())
    }
}

pub(crate) struct System {
    /// The hypotheses, each in canonical order, without repetitions.
    pub(super) hypotheses: Vec<Poly>,
    /// The thesis polynomial of each alternative of the statement.
    thesis: Vec<Poly>,
    pub(super) var_count: usize,
    pub(super) free_vars: Vec<bool>,
    /// The free points among the predecessors, in construction order.
    pub(super) free_points: Vec<Id>,
    pub(super) point_vars: BTreeMap<Id, [usize; 2]>,
    /// The first coordinate of each point on a path (free variables too).
    pub(super) path_points: Vec<Id>,
    line_vars: BTreeMap<Id, [usize; 4]>,
    circle_vars: BTreeMap<Id, [usize; 4]>,
    parabola_feet: BTreeMap<Id, [usize; 2]>,
    /// An ellipse or hyperbola of two foci and a point: its generic point
    /// and the four auxiliary distances.
    focal_conics: BTreeMap<Id, [usize; 6]>,
    focal_path_distances: BTreeMap<Id, (Id, [usize; 2])>,
    tangent_contacts: BTreeMap<(Id, Id), [usize; 2]>,
    radius_vars: BTreeMap<Id, usize>,
    pending_distinct_outputs: Vec<(Id, [usize; 2])>,
    /// How many coordinates of the first two free points are fixed.
    fixed_coordinates: usize,
    budget_vars: usize,
    /// The rank of the proof when it is decided again
    /// ([`IntersectionTranslations::replay_rank`]).
    pub(super) replay_rank: Option<usize>,
    /// The reference leaves the proof result unknown.
    unknown: bool,
    /// The statement is an arithmetic formula the reference has its CAS
    /// rewrite, which also words its conditions.
    pub(super) formula: Option<Formula>,
}

type Built = Result<System, Outcome>;

impl System {
    pub(super) fn build(
        c: &Construction,
        statement: Id,
        budget: &Budget,
        intersections: &mut IntersectionTranslations,
    ) -> Built {
        if let Some((Bin::Element, [Operand::Object(point), Operand::Object(path)])) =
            crate::expr::comparison(c, statement)
        {
            // AlgoIsOnPath uses variables for a circle, parabola or focal
            // conic. AlgoConicFivePoints supplies polynomial coefficients instead.
            if c.kind(point) == Kind::Point
                && matches!(
                    c.def(path),
                    Def::GeneralConic(GeneralConicDef::FivePoints(_))
                )
            {
                return Err(Outcome::Unknown);
            }
        }
        let mut system = Self::hypotheses(c, statement, budget, intersections)?;
        let done = match c.def(statement) {
            Def::Predicate(predicate) => system.statement(c, predicate, budget),
            _ => system.expression(c, statement, budget),
        };
        if done.is_none() {
            return Err(if system.unknown {
                Outcome::Unknown
            } else {
                Outcome::Undecided
            });
        }
        Ok(system)
    }

    /// The translation of the construction the statement depends on
    /// (`AlgebraicStatement.setHypotheses`).
    pub(super) fn hypotheses(
        c: &Construction,
        statement: Id,
        budget: &Budget,
        intersections: &mut IntersectionTranslations,
    ) -> Built {
        if c.kind(statement) != Kind::Boolean {
            return Err(Outcome::Undecided);
        }
        match c.def(statement) {
            Def::Predicate(_) => {}
            // A Boolean without a parent algorithm is trusted
            // (`Prover.decideStatement`, step 2).
            Def::Boolean(_) => return Err(constant(c.value(statement))),
            Def::Expr(_) if c.reads(statement).is_empty() => {
                return Err(constant(c.value(statement)))
            }
            Def::Expr(_) => {}
            _ => return Err(Outcome::Undecided),
        }
        let mut system = System {
            hypotheses: Vec::new(),
            thesis: Vec::new(),
            var_count: 0,
            free_vars: Vec::new(),
            free_points: Vec::new(),
            point_vars: BTreeMap::new(),
            path_points: Vec::new(),
            line_vars: BTreeMap::new(),
            circle_vars: BTreeMap::new(),
            parabola_feet: BTreeMap::new(),
            focal_conics: BTreeMap::new(),
            focal_path_distances: BTreeMap::new(),
            tangent_contacts: BTreeMap::new(),
            radius_vars: BTreeMap::new(),
            pending_distinct_outputs: Vec::new(),
            fixed_coordinates: 4,
            budget_vars: MAX_VARS,
            replay_rank: intersections.replay_rank,
            unknown: false,
            formula: None,
        };
        let predecessors = predecessors(c, statement).ok_or(Outcome::Undecided)?;
        // A line of fixed slope (an axis) makes the reference give up, and so
        // does an object without polynomials.
        if predecessors
            .iter()
            .any(|&id| matches!(c.def(id), Def::XAxis | Def::YAxis) || without_polynomials(c, id))
        {
            return Err(Outcome::Unknown);
        }
        for &id in &predecessors {
            system.object(c, id, budget, intersections).ok_or({
                if system.unknown {
                    Outcome::Unknown
                } else {
                    Outcome::Undecided
                }
            })?;
        }
        for (other, p) in std::mem::take(&mut system.pending_distinct_outputs) {
            // An output that the statement does not read has no equations,
            // but the reference names it in the distinctness equation all
            // the same, with two variables that are bound to nothing.
            system
                .distinct_from_output(p, other, budget)
                .ok_or(Outcome::Undecided)?;
        }
        Ok(system)
    }

    fn new_var(&mut self, free: bool) -> Option<usize> {
        if self.var_count >= self.budget_vars {
            return None;
        }
        self.var_count += 1;
        self.free_vars.push(free);
        Some(self.var_count - 1)
    }

    fn add(&mut self, p: Poly) {
        let p = p.canonical();
        if !p.is_zero() && !self.hypotheses.contains(&p) {
            self.hypotheses.push(p);
        }
    }

    fn point(&self, id: Id) -> Option<[usize; 2]> {
        self.point_vars.get(&id).copied()
    }

    fn line(&self, id: Id) -> Option<[usize; 4]> {
        self.line_vars.get(&id).copied()
    }

    fn circle(&self, id: Id) -> Option<[usize; 4]> {
        self.circle_vars.get(&id).copied()
    }

    /// The variables of a circle, or of an ellipse with one point as both
    /// foci, that is a circle at present.
    fn present_circle(&self, c: &Construction, id: Id) -> Option<[usize; 4]> {
        self.circle(id).filter(|_| {
            proper_circle(c, id)
                || c.kind(id) == Kind::Conic
                    && c.conic(id)
                        .is_some_and(|conic| conic.ty == ConicType::Circle)
        })
    }

    /// Adds the variables and equations of one predecessor.
    fn object(
        &mut self,
        c: &Construction,
        id: Id,
        budget: &Budget,
        intersections: &mut IntersectionTranslations,
    ) -> Option<()> {
        let def = c.def(id);
        match def {
            // Numbers without a parent algorithm or with an arithmetic
            // definition are not part of the algebraic translation.
            Def::Number(_) => return Some(()),
            // A distance of two points has no equations, but its variables
            // are the coordinates of both points, and as for a point on a
            // path the first one is declared free.
            Def::Distance(p, q) if c.kind(p) == Kind::Point && c.kind(q) == Kind::Point => {
                let [x, _] = self.point(p)?;
                self.point(q)?;
                self.free_vars[x] = true;
            }
            Def::Expr(d)
                if matches!(d.kind(), Kind::Number | Kind::Point)
                    && crate::expr::source_entry(c, d).has_if_algorithm =>
            {
                self.unknown = true;
                return None;
            }
            Def::Expr(d) if d.kind() == Kind::Number => return Some(()),
            Def::FreePoint { .. } => {
                let x = self.new_var(true)?;
                let y = self.new_var(true)?;
                self.point_vars.insert(id, [x, y]);
                self.free_points.push(id);
            }
            Def::Line(..)
            | Def::Segment(..)
            | Def::Vector(VectorDef::RayPoints(..))
            | Def::Perpendicular { .. }
            | Def::Parallel { .. }
            | Def::Lines(LineDef::BisectorPoints(..) | LineDef::BisectorSegment(_)) => {
                let vars = self.line_of(c, def)?;
                self.line_vars.insert(id, vars);
            }
            Def::Lines(LineDef::TangentPoint { point, circle, .. }) => {
                let vars = self.tangent_from_point(c, point, circle, budget)?;
                self.line_vars.insert(id, vars);
            }
            Def::Midpoint(p, q) => {
                let ([p1, p2], [q1, q2]) = (self.point(p)?, self.point(q)?);
                self.midpoint(id, [p1, p2, q1, q2])?;
            }
            Def::Conic(ConicDef::MidpointSegment(s)) => self.midpoint(id, self.line(s)?)?,
            Def::IntersectLines(g, h) => {
                let g = self.line(g)?;
                let h = self.line(h)?;
                let x = self.new_var(false)?;
                let y = self.new_var(false)?;
                self.add(collinear([g[0], g[1]], [g[2], g[3]], [x, y], budget)?);
                self.add(collinear([h[0], h[1]], [h[2], h[3]], [x, y], budget)?);
                self.point_vars.insert(id, [x, y]);
            }
            Def::IntersectLineConic(d) if self.parabola_feet.contains_key(&d.conic) => {
                // AlgoIntersectSingle delegates to the same algebraic
                // adapter for either selector. Its cache is read before
                // checking the conic's current type.
                let cached = intersections.constraints.contains_key(&id);
                if !cached
                    && !c
                        .conic(d.conic)
                        .is_some_and(|conic| conic.ty == ConicType::Parabola)
                {
                    return None;
                }
                let p = [self.new_var(false)?, self.new_var(false)?];
                let [a, b, x, y] = self.line(d.line)?;
                let foot = self.parabola_feet[&d.conic];
                for equation in self.parabola_incidence(c, d.conic, p, foot, budget)? {
                    self.add(equation);
                }
                self.add(collinear(p, [a, b], [x, y], budget)?);
                if !cached {
                    intersections.insert(id, IntersectionConstraint::None)?;
                }
                self.point_vars.insert(id, p);
            }
            Def::IntersectLineConic(d) if self.focal_conics.contains_key(&d.conic) => {
                // The adapter is cached per output and read before the
                // conic's current type is checked.
                let cached = intersections.constraints.get(&id).map(|&(_, way)| way);
                match (cached, c.conic(d.conic)?.ty) {
                    (Some(IntersectionConstraint::General), _)
                    | (None, ConicType::Ellipse | ConicType::Hyperbola | ConicType::Parabola) => {}
                    (Some(_), _) | (None, ConicType::Circle) => {
                        return self.circle_intersection(c, id, budget, intersections)
                    }
                    // Any other current type makes the reference's adapter
                    // throw: the proof is unknown.
                    _ => {
                        self.unknown = true;
                        return None;
                    }
                }
                // AlgoIntersectLineConic puts the intersection in the place
                // of the conic's generic point.
                let p = [self.new_var(false)?, self.new_var(false)?];
                let [a, b, x, y] = self.line(d.line)?;
                let [_, _, d1, d2, e1, e2] = self.focal_conics[&d.conic];
                self.add_focal_conic_equations(c, d.conic, [p[0], p[1], d1, d2, e1, e2], budget)?;
                self.add(collinear(p, [a, b], [x, y], budget)?);
                if cached.is_none() {
                    intersections.insert(id, IntersectionConstraint::General)?;
                }
                self.point_vars.insert(id, p);
            }
            Def::IntersectLineConic(_)
            | Def::IntersectLineCircle { .. }
            | Def::IntersectConics(_)
            | Def::IntersectCircles { .. } => {
                self.circle_intersection(c, id, budget, intersections)?;
            }
            Def::CircleThrough { center, through } => {
                let [m1, m2] = self.point(center)?;
                let [p1, p2] = self.point(through)?;
                self.circle_vars.insert(id, [m1, m2, p1, p2]);
            }
            Def::CircleRadius { center, radius } if matches!(c.def(radius), Def::Number(_)) => {
                let [m1, m2] = self.point(center)?;
                let p1 = self.new_var(false)?;
                let p2 = self.new_var(false)?;
                let r = if let Some(&r) = self.radius_vars.get(&radius) {
                    r
                } else {
                    let r = self.new_var(false)?;
                    self.radius_vars.insert(radius, r);
                    r
                };
                self.add(
                    square_distance([m1, m2], [p1, p2], budget)?
                        .sub(&v(r).mul(&v(r), budget)?, budget)?,
                );
                self.circle_vars.insert(id, [m1, m2, p1, p2]);
                // A numeric radius prevents fixing the second free point.
                self.fixed_coordinates = 2;
            }
            Def::Conic(ConicDef::ThroughThree(p, q, r)) => {
                let a = self.point(p)?;
                let b = self.point(q)?;
                let d = self.point(r)?;
                let o1 = self.new_var(false)?;
                let o2 = self.new_var(false)?;
                self.add(equidistant(a, [o1, o2], b, budget)?);
                self.add(equidistant(a, [o1, o2], d, budget)?);
                self.circle_vars.insert(id, [o1, o2, a[0], a[1]]);
            }
            Def::GeneralConic(GeneralConicDef::Parabola { .. }) => {
                let p = [self.new_var(false)?, self.new_var(false)?];
                let foot = [self.new_var(false)?, self.new_var(false)?];
                self.parabola_feet.insert(id, foot);
                for equation in self.parabola_incidence(c, id, p, foot, budget)? {
                    self.add(equation);
                }
            }
            Def::GeneralConic(GeneralConicDef::FociPoint {
                f1,
                f2,
                through,
                hyperbola,
            }) => {
                // An ellipse with one point as both foci is a circle for the
                // reference.
                let center @ [ox, oy] = self.point(f1)?;
                if center == self.point(f2)? {
                    let [x, y] = self.point(through).filter(|_| !hyperbola)?;
                    self.circle_vars.insert(id, [ox, oy, x, y]);
                    return Some(());
                }
                let vars = [
                    self.new_var(false)?,
                    self.new_var(false)?,
                    self.new_var(false)?,
                    self.new_var(false)?,
                    self.new_var(false)?,
                    self.new_var(false)?,
                ];
                self.add_focal_conic_equations(c, id, vars, budget)?;
                self.focal_conics.insert(id, vars);
            }
            Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => {
                let x = self.new_var(true)?;
                let y = self.new_var(false)?;
                if let Some(l) = self.line(path) {
                    self.add(collinear([l[0], l[1]], [l[2], l[3]], [x, y], budget)?);
                    // A point on a line keeps the second free point free
                    // (`ProverBotanasMethod.setHypotheses`).
                    self.fixed_coordinates = 2;
                } else if let Some(k) = self.present_circle(c, path) {
                    self.add(equidistant([k[2], k[3]], [k[0], k[1]], [x, y], budget)?);
                } else if self.parabola_feet.contains_key(&path) {
                    let foot = [self.new_var(false)?, self.new_var(false)?];
                    for equation in self.parabola_incidence(c, path, [x, y], foot, budget)? {
                        self.add(equation);
                    }
                } else if let Some(&[_, _, d1, d2, ..]) = self.focal_conics.get(&path) {
                    let [e1, e2] = [self.new_var(false)?, self.new_var(false)?];
                    self.add_focal_conic_equations(c, path, [x, y, d1, d2, e1, e2], budget)?;
                    self.focal_path_distances.insert(id, (path, [e1, e2]));
                } else {
                    return None;
                }
                self.point_vars.insert(id, [x, y]);
                self.path_points.push(id);
            }
            _ => return None,
        }
        Some(())
    }

    /// Like the reference's substitution, reuse the conic's foot variables
    /// when adding its equations for an intersection point.
    fn parabola(&self, c: &Construction, conic: Id) -> Option<([usize; 2], [usize; 4])> {
        let Def::GeneralConic(GeneralConicDef::Parabola { focus, directrix }) = c.def(conic) else {
            return None;
        };
        Some((self.point(focus)?, self.line(directrix)?))
    }

    fn parabola_incidence(
        &self,
        c: &Construction,
        conic: Id,
        p: [usize; 2],
        foot: [usize; 2],
        budget: &Budget,
    ) -> Option<[Poly; 3]> {
        let (f, directrix @ [a, b, x, y]) = self.parabola(c, conic)?;
        Some([
            equidistant(f, p, foot, budget)?,
            collinear([a, b], [x, y], foot, budget)?,
            perpendicular([p[0], p[1], foot[0], foot[1]], directrix, budget)?,
        ])
    }

    fn tangent_from_point(
        &mut self,
        c: &Construction,
        point: Id,
        conic: Id,
        budget: &Budget,
    ) -> Option<[usize; 4]> {
        let p @ [px, py] = self.point(point)?;
        let t @ [tx, ty] = [self.new_var(false)?, self.new_var(false)?];
        if proper_circle(c, conic) {
            let [ox, oy, rx, ry] = self.circle(conic)?;
            if on_by_construction(c, point, conic) {
                // Rotate the centre around the point by a quarter turn.
                self.add(linear(&[(1, px), (1, py), (-1, oy), (-1, tx)]));
                self.add(linear(&[(1, py), (1, ox), (-1, px), (-1, ty)]));
                return Some([px, py, tx, ty]);
            }
            // T lies on the circle and on the circle with diameter OP.
            let m @ [mx, my] = [self.new_var(false)?, self.new_var(false)?];
            self.add(linear(&[(2, mx), (-1, ox), (-1, px)]));
            self.add(linear(&[(2, my), (-1, oy), (-1, py)]));
            self.add(equidistant(t, m, p, budget)?);
            self.add(equidistant(t, [ox, oy], [rx, ry], budget)?);
            if let Some(other) = self.tangent_contacts.insert((point, conic), t) {
                self.add_distinct(t, other, budget)?;
            }
            return Some([tx, ty, px, py]);
        }
        let (focus @ [fx, fy], directrix @ [a, b, x, y]) = self.parabola(c, conic)?;
        let mirror @ [mx, my] = [self.new_var(false)?, self.new_var(false)?];
        self.add(collinear(mirror, [a, b], [x, y], budget)?);
        self.add(equidistant(focus, p, mirror, budget)?);
        if on_by_construction(c, point, conic) {
            // The tangent passes through the midpoint of the focus and its mirror.
            self.add(linear(&[(2, tx), (-1, fx), (-1, mx)]));
            self.add(linear(&[(2, ty), (-1, fy), (-1, my)]));
        } else {
            let line = [tx, ty, px, py];
            self.add(perpendicular([fx, fy, mx, my], line, budget)?);
            self.add(perpendicular([mx, my, tx, ty], directrix, budget)?);
            self.add_distinct(t, p, budget)?;
        }
        Some([tx, ty, px, py])
    }

    /// The five equations of an ellipse or hyperbola of foci and a point in
    /// the variables `[px, py, d1, d2, e1, e2]`: the sums (differences) of
    /// the distances to the foci agree for `through` and for `(px, py)`,
    /// and each squared distance is one of the auxiliary variables squared.
    fn add_focal_conic_equations(
        &mut self,
        c: &Construction,
        conic: Id,
        [px, py, d1, d2, e1, e2]: [usize; 6],
        budget: &Budget,
    ) -> Option<()> {
        let Def::GeneralConic(GeneralConicDef::FociPoint {
            f1,
            f2,
            through,
            hyperbola,
        }) = c.def(conic)
        else {
            return None;
        };
        let (a, b, q) = (self.point(f1)?, self.point(f2)?, self.point(through)?);
        let signed = if hyperbola {
            [(1, d1), (-1, d2), (-1, e1), (1, e2)]
        } else {
            [(1, d1), (1, d2), (-1, e1), (-1, e2)]
        };
        self.add(linear(&signed));
        for (auxiliary, distance) in [
            (d1, square_distance(a, q, budget)?),
            (d2, square_distance(b, q, budget)?),
            (e1, square_distance(a, [px, py], budget)?),
            (e2, square_distance(b, [px, py], budget)?),
        ] {
            self.add(distance.sub(&v(auxiliary).mul(&v(auxiliary), budget)?, budget)?);
        }
        Some(())
    }

    fn focal_incidence(
        &mut self,
        c: &Construction,
        conic: Id,
        point: Id,
        p: [usize; 2],
        budget: &Budget,
    ) -> Option<Poly> {
        let Def::GeneralConic(GeneralConicDef::FociPoint {
            f1,
            f2,
            through,
            hyperbola,
        }) = c.def(conic)
        else {
            return None;
        };
        let [_, _, d1, d2, ..] = self.focal_conics[&conic];
        let [e1, e2] = match self.focal_path_distances.get(&point) {
            Some(&(path, distances)) if path == conic => distances,
            _ if through == point => [d1, d2],
            _ => {
                let distances = [self.new_var(false)?, self.new_var(false)?];
                for (focus, distance) in [(f1, distances[0]), (f2, distances[1])] {
                    let squared = square_distance(self.point(focus)?, p, budget)?;
                    self.add(squared.sub(&v(distance).mul(&v(distance), budget)?, budget)?);
                }
                distances
            }
        };
        let sign = if hyperbola { -1 } else { 1 };
        Some(linear(&[(1, d1), (sign, d2), (-1, e1), (-sign, e2)]))
    }

    fn circle_intersection(
        &mut self,
        c: &Construction,
        id: Id,
        budget: &Budget,
        intersections: &mut IntersectionTranslations,
    ) -> Option<()> {
        let ([first, second], indexed) = circle_output(c, id)?;
        let two_circles = c.kind(first) == Kind::Circle;
        let cached = intersections
            .constraints
            .get(&id)
            .map(|&(_, constraint)| constraint);
        // GeoConicND.isCircle reads the retained type even when undefined.
        let is_circle = |id| {
            proper_circle(c, id)
                || (c.circle_record(id).or_else(|| c.conic(id)))
                    .is_some_and(|conic| conic.ty == ConicType::Circle)
        };
        if cached.is_none() {
            let missing_second = !is_circle(second);
            let missing_first = two_circles && !is_circle(first);
            if missing_second || missing_first {
                // The reference reports an unknown proof if an undefined
                // conic has no retained circle type for the intersection.
                let unsupported_circle_type = |circle| {
                    matches!(
                        c.value(circle),
                        Value::Undefined | Value::Circle { r: 0.0, .. }
                    )
                };
                self.unknown = (missing_second && unsupported_circle_type(second))
                    || (missing_first && unsupported_circle_type(first));
                return None;
            }
        }
        let p = [self.new_var(false)?, self.new_var(false)?];
        if two_circles {
            let [a, b, x, y] = self.circle(first)?;
            self.add(equidistant([x, y], [a, b], p, budget)?);
        } else {
            let [a, b, x, y] = self.line(first)?;
            self.add(collinear([a, b], [x, y], p, budget)?);
        }
        // Of a focal conic that is a circle at present the reference reads
        // the first four variables as those of a circle.
        let [a, b, x, y] = match self.focal_conics.get(&second) {
            Some(&[a, b, x, y, ..]) => [a, b, x, y],
            None => self.circle(second)?,
        };
        self.add(equidistant([x, y], [a, b], p, budget)?);

        let constraint = match cached {
            Some(constraint) => constraint,
            None => {
                let constraint = intersection_constraint(
                    c,
                    id,
                    [first, second],
                    indexed,
                    budget,
                    intersections,
                )?;
                intersections.insert(id, constraint)?;
                constraint
            }
        };
        match constraint {
            IntersectionConstraint::General | IntersectionConstraint::None => {}
            IntersectionConstraint::DistinctOutput(other) => {
                if let Some(q) = self.point(other) {
                    self.add_distinct(p, q, budget)?;
                } else {
                    self.pending_distinct_outputs.push((other, p));
                }
            }
            IntersectionConstraint::ExcludedPoint(other) => {
                self.add_distinct(p, self.point(other)?, budget)?;
            }
            IntersectionConstraint::MissingEquation => {
                // The reference's worker stops at the null equation and
                // leaves the result at its initial value, UNKNOWN.
                self.unknown = true;
                return None;
            }
        }
        self.point_vars.insert(id, p);
        Some(())
    }

    /// The midpoint `id` of two points, given or the ends of a segment.
    fn midpoint(&mut self, id: Id, [p1, p2, q1, q2]: [usize; 4]) -> Option<()> {
        let [m1, m2] = [self.new_var(false)?, self.new_var(false)?];
        self.add(linear(&[(2, m1), (-1, p1), (-1, q1)]));
        self.add(linear(&[(2, m2), (-1, p2), (-1, q2)]));
        self.point_vars.insert(id, [m1, m2]);
        Some(())
    }

    /// The variables of two points on a line, ray or segment, an object or a
    /// command inside the statement, with their equations.
    fn line_of(&mut self, c: &Construction, def: Def) -> Option<[usize; 4]> {
        let ends = match def {
            Def::Line(p, q) | Def::Segment(p, q) | Def::Vector(VectorDef::RayPoints(p, q))
                if c.kind(p) == Kind::Point && c.kind(q) == Kind::Point =>
            {
                let ([a1, a2], [b1, b2]) = (self.point(p)?, self.point(q)?);
                return Some([a1, a2, b1, b2]);
            }
            Def::Perpendicular { through, to } => {
                // The second point of the line is the through point moved
                // by the direction of `to` turned a quarter.
                let [p1, p2] = self.point(through)?;
                let [a1, a2, b1, b2] = self.line(to)?;
                let [n1, n2] = [self.new_var(false)?, self.new_var(false)?];
                self.add(linear(&[(1, b1), (-1, a1), (1, p2), (-1, n2)]));
                self.add(linear(&[(1, p1), (-1, b2), (1, a2), (-1, n1)]));
                return Some([n1, n2, p1, p2]);
            }
            Def::Parallel { through, to } => {
                let [c1, c2] = self.point(through)?;
                let [a1, a2, b1, b2] = self.line(to)?;
                let [d1, d2] = [self.new_var(false)?, self.new_var(false)?];
                self.add(linear(&[(1, d1), (-1, c1), (-1, b1), (1, a1)]));
                self.add(linear(&[(1, d2), (-1, c2), (-1, b2), (1, a2)]));
                return Some([d1, d2, c1, c2]);
            }
            Def::Lines(LineDef::BisectorPoints(p, q)) => {
                let ([a1, a2], [b1, b2]) = (self.point(p)?, self.point(q)?);
                [a1, a2, b1, b2]
            }
            Def::Lines(LineDef::BisectorSegment(s)) => self.line(s)?,
            _ => return None,
        };
        let [a1, a2, b1, b2] = ends;
        let vars @ [c1, c2, d1, d2] = [
            self.new_var(false)?,
            self.new_var(false)?,
            self.new_var(false)?,
            self.new_var(false)?,
        ];
        self.add(linear(&[(2, c1), (-1, a1), (-1, b1)]));
        self.add(linear(&[(2, c2), (-1, a2), (-1, b2)]));
        self.add(linear(&[(1, d2), (-1, c2), (-1, c1), (1, a1)]));
        self.add(linear(&[(1, d1), (-1, c1), (1, c2), (-1, a2)]));
        Some(vars)
    }

    fn distinct_from_output(&mut self, p: [usize; 2], other: Id, budget: &Budget) -> Option<()> {
        let q = match self.point(other) {
            Some(q) => q,
            None => {
                let q = [self.new_var(false)?, self.new_var(false)?];
                self.point_vars.insert(other, q);
                q
            }
        };
        self.add_distinct(p, q, budget)
    }

    fn add_distinct(&mut self, p: [usize; 2], q: [usize; 2], budget: &Budget) -> Option<()> {
        let t = self.new_var(false)?;
        self.add(distinct(p, q, t, budget)?);
        Some(())
    }

    fn statement(&mut self, c: &Construction, p: PredicateDef, budget: &Budget) -> Option<()> {
        let alternatives: Vec<Vec<Poly>> = match p {
            PredicateDef::Collinear(a, b, d) => {
                let (a, b, d) = (self.point(a)?, self.point(b)?, self.point(d)?);
                vec![vec![collinear(a, b, d, budget)?]]
            }
            PredicateDef::Parallel(g, h) => {
                let (g, h) = (self.line(g)?, self.line(h)?);
                vec![vec![parallel(g, h, budget)?]]
            }
            PredicateDef::Perpendicular(g, h) => {
                let (g, h) = (self.line(g)?, self.line(h)?);
                vec![vec![perpendicular(g, h, budget)?]]
            }
            PredicateDef::Concurrent(f, g, h) => {
                let lines = [self.line(f)?, self.line(g)?, self.line(h)?];
                let x = self.new_var(false)?;
                let y = self.new_var(false)?;
                let polys = lines
                    .iter()
                    .map(|l| collinear([l[0], l[1]], [l[2], l[3]], [x, y], budget))
                    .collect::<Option<Vec<_>>>()?;
                vec![polys]
            }
            PredicateDef::Concyclic(a, b, d, e) => {
                let points = [
                    self.point(a)?,
                    self.point(b)?,
                    self.point(d)?,
                    self.point(e)?,
                ];
                vec![vec![concyclic(points, budget)?]]
            }
            PredicateDef::Equal(a, b) => self.equal(c, a, b, budget)?,
            PredicateDef::Congruent(a, b) => self.congruent(c, a, b, budget)?,
            PredicateDef::Tangent { line, circle } if proper_circle(c, circle) => {
                let [ax, ay, bx, by] = self.line(line)?;
                let [ox, oy, rx, ry] = self.circle(circle)?;
                let [tx, ty] = [self.new_var(false)?, self.new_var(false)?];
                vec![vec![
                    collinear([tx, ty], [ax, ay], [bx, by], budget)?,
                    perpendicular([tx, ty, ax, ay], [tx, ty, ox, oy], budget)?,
                    equidistant([tx, ty], [ox, oy], [rx, ry], budget)?,
                ]]
            }
            PredicateDef::Tangent { line, circle } if self.parabola_feet.contains_key(&circle) => {
                let [ax, ay, bx, by] = self.line(line)?;
                let ([fx, fy], [a, b, x, y]) = self.parabola(c, circle)?;
                let foot @ [tx, ty] = [self.new_var(false)?, self.new_var(false)?];
                let mirror @ [mx, my] = [self.new_var(false)?, self.new_var(false)?];
                vec![vec![
                    collinear(foot, [ax, ay], [bx, by], budget)?,
                    perpendicular([tx, ty, ax, ay], [tx, ty, fx, fy], budget)?,
                    linear(&[(2, tx), (-1, fx), (-1, mx)]),
                    linear(&[(2, ty), (-1, fy), (-1, my)]),
                    collinear(mirror, [a, b], [x, y], budget)?,
                ]]
            }
            _ => return None,
        };
        for alternative in alternatives {
            let (thesis, rest) = alternative.split_last()?;
            for p in rest {
                self.add(p.clone());
            }
            self.thesis.push(thesis.clone());
        }
        Some(())
    }

    /// A statement written as a Boolean expression
    /// (`DependentBooleanAdapter.getBotanaPolynomials`). Two objects
    /// compared with `==` are congruent (`AlgoAreCongruent`); a formula over
    /// segments is rewritten by eliminating the segment variables
    /// ([`Self::formula`]); `∥` and `⟂` of two lines are `AlgoAreParallel`
    /// and `AlgoArePerpendicular`. The other operations have no translation.
    fn expression(&mut self, c: &Construction, statement: Id, budget: &Budget) -> Option<()> {
        let (op, [left, right]) = crate::expr::comparison(c, statement)?;
        if let (Bin::Element, Operand::Object(point_id)) = (op, left) {
            let point = self.point(point_id)?;
            let path = match right {
                Operand::Object(path) => path,
                Operand::Segment([a, b]) => {
                    self.thesis
                        .push(collinear(point, self.point(a)?, self.point(b)?, budget)?);
                    return Some(());
                }
                _ => return None,
            };
            let thesis = match c.kind(path) {
                Kind::Line | Kind::Ray => {
                    let [ax, ay, bx, by] = self.line(path)?;
                    collinear(point, [ax, ay], [bx, by], budget)?
                }
                Kind::Circle | Kind::Conic if self.present_circle(c, path).is_some() => {
                    let [ox, oy, rx, ry] = self.circle(path)?;
                    equidistant(point, [ox, oy], [rx, ry], budget)?
                }
                Kind::Conic if self.parabola_feet.contains_key(&path) => {
                    let foot = [self.new_var(false)?, self.new_var(false)?];
                    let [same_distance, on_directrix, normal] =
                        self.parabola_incidence(c, path, point, foot, budget)?;
                    self.add(on_directrix);
                    self.add(normal);
                    same_distance
                }
                Kind::Conic if self.focal_conics.contains_key(&path) => {
                    self.focal_incidence(c, path, point_id, point, budget)?
                }
                _ => return None,
            };
            self.thesis.push(thesis);
            return Some(());
        }
        let expr = crate::expr::boolean_entry(c, statement)?;
        if let Node::Bin(Bin::Parallel | Bin::Perpendicular, g, h) = expr.nodes[expr.root as usize]
        {
            let sides = [g, h].map(|side| expr.nodes[side as usize]);
            let lines = sides.map(|side| match side {
                Node::Obj(id) => self.line(id),
                Node::Cmd(def, _) => self.line_of(c, def),
                _ => None,
            });
            if let [Some(g), Some(h)] = lines {
                self.thesis.push(match op {
                    Bin::Parallel => parallel(g, h, budget)?,
                    _ => perpendicular(g, h, budget)?,
                });
                return Some(());
            }
            // The reference translates more commands than the kernel.
            if sides.iter().any(|side| matches!(side, Node::Cmd(..))) {
                return None;
            }
        }
        if op != Bin::Equal {
            self.unknown = true;
            return None;
        }
        let objects = match expr.nodes[expr.root as usize] {
            Node::Bin(_, l, r) => match (expr.nodes[l as usize], expr.nodes[r as usize]) {
                (Node::Obj(a), Node::Obj(b)) => Some((a, b)),
                _ => None,
            },
            _ => None,
        };
        let alternatives = match (left, right) {
            // Two objects that are not numbers (`AlgoAreCongruent`).
            // Two segments compare by length below, from their endpoints: a
            // replaced operand need not be among the predecessors.
            (Operand::Segment(_), Operand::Segment(_)) => {
                let (k, l) = (self.segment_vars(c, left)?, self.segment_vars(c, right)?);
                let length = |v: [usize; 4]| square_distance([v[0], v[1]], [v[2], v[3]], budget);
                vec![vec![length(k)?.sub(&length(l)?, budget)?]]
            }
            _ if objects
                .is_some_and(|(a, b)| c.kind(a) != Kind::Number && c.kind(b) != Kind::Number) =>
            {
                let (a, b) = objects?;
                self.congruent(c, a, b, budget)?
            }
            (
                Operand::Segment(_) | Operand::Object(_),
                Operand::Segment(_) | Operand::Object(_),
            ) if self.segment_vars(c, left).is_some() && self.segment_vars(c, right).is_some() => {
                let (k, l) = (self.segment_vars(c, left)?, self.segment_vars(c, right)?);
                let length = |v: [usize; 4]| square_distance([v[0], v[1]], [v[2], v[3]], budget);
                vec![vec![length(k)?.sub(&length(l)?, budget)?]]
            }
            _ => vec![self.formula(c, statement, budget)?],
        };
        self.push_alternatives(alternatives);
        Some(())
    }

    /// The endpoint variables of a segment operand.
    fn segment_vars(&self, c: &Construction, operand: Operand) -> Option<[usize; 4]> {
        match operand {
            Operand::Segment([a, b]) => {
                let ([a1, a2], [b1, b2]) = (self.point(a)?, self.point(b)?);
                Some([a1, a2, b1, b2])
            }
            Operand::Object(id) if c.kind(id) == Kind::Segment => self.line(id),
            _ => None,
        }
    }

    /// `AlgoAreCongruent` of two objects that are not numbers.
    fn congruent(
        &mut self,
        c: &Construction,
        a: Id,
        b: Id,
        budget: &Budget,
    ) -> Option<Vec<Vec<Poly>>> {
        let line = |k: Kind| matches!(k, Kind::Line | Kind::Segment | Kind::Ray);
        match (c.kind(a), c.kind(b)) {
            (Kind::Point, Kind::Point) => self.equal(c, a, b, budget),
            (Kind::Segment, Kind::Segment) => {
                let (k, l) = (self.line(a)?, self.line(b)?);
                let length = |v: [usize; 4]| square_distance([v[0], v[1]], [v[2], v[3]], budget);
                Some(vec![vec![length(k)?.sub(&length(l)?, budget)?]])
            }
            (k, l) if line(k) && line(l) => {
                let (g, h) = (self.line(a)?, self.line(b)?);
                Some(vec![
                    vec![collinear([g[0], g[1]], [g[2], g[3]], [h[0], h[1]], budget)?],
                    vec![collinear([g[0], g[1]], [g[2], g[3]], [h[2], h[3]], budget)?],
                ])
            }
            (Kind::Circle, Kind::Circle) => {
                if !proper_circle(c, a) || !proper_circle(c, b) {
                    return None;
                }
                let (k, l) = (self.circle(a)?, self.circle(b)?);
                let radius = |v: [usize; 4]| square_distance([v[0], v[1]], [v[2], v[3]], budget);
                Some(vec![vec![radius(k)?.sub(&radius(l)?, budget)?]])
            }
            _ => None,
        }
    }

    /// A formula over segments and numbers (`getStrForGiac`): with a
    /// variable `s` for each segment and `v` for its length, the CAS
    /// eliminates the `s` from the formula and `s^2 = v^2`; the result in
    /// the `v` is the thesis, and `v^2 = |PQ|^2` for each segment `PQ` are
    /// hypotheses. Only the first point is fixed. The kernel computes the
    /// elimination with its own basis; a result with more than one element
    /// (the reference takes the first of the CAS's list) is undecided.
    fn formula(&mut self, c: &Construction, statement: Id, budget: &Budget) -> Option<Vec<Poly>> {
        let expr = crate::expr::boolean_entry(c, statement)?;
        let Node::Bin(Bin::Equal, lhs, rhs) = expr.nodes[expr.root as usize] else {
            return None;
        };
        // A distance operand of the root becomes the first segment between
        // its points, or else a new one, which the formula translation labels
        // and then cannot read back: the reference answers unknown
        // (`prove-expression-017`), whether or not an earlier proof already
        // replaced it.
        let replaced_distance = |side: u32| {
            let segment_object = matches!(expr.nodes[side as usize],
                Node::Obj(id) if matches!(c.def(id), Def::Segment(..)));
            !segment_object && matches!(crate::expr::operand(c, expr, side), Operand::Segment(_))
        };
        let segment = |side: u32| {
            let Operand::Segment([p, q]) = crate::expr::operand(c, expr, side) else {
                return None;
            };
            if matches!(expr.nodes[side as usize], Node::Num(_)) {
                return None;
            }
            (0..c.len()).map(Id).find(|&id| {
                c.exists(id)
                    && (c.side_endpoints(id))
                        .is_some_and(|(a, b)| [a, b] == [p, q] || [b, a] == [p, q])
            })
        };
        if [lhs, rhs]
            .iter()
            .any(|&side| replaced_distance(side) && segment(side).is_none())
        {
            self.unknown = true;
            return None;
        }
        // Named numbers and powers can write a formula that is much longer
        // than its text.
        let reading = Budget::new(FORMULA_WORK);
        let mut reader = FormulaReader {
            c,
            budget: &reading,
            numbers: Vec::new(),
            segments: Vec::new(),
            unknown: false,
        };
        // A number that is an operand of the comparison stands for its
        // expression.
        let [left, right] = [lhs, rhs].map(|side| match expr.nodes[side as usize] {
            _ if replaced_distance(side) => Err(segment(side)),
            Node::Obj(id) => Ok(arithmetic(c, id).unwrap_or((expr, side))),
            _ => Ok((expr, side)),
        });
        // The reference takes a side without an operation only as a segment
        // on the left of a number.
        let number = match expr.nodes[lhs as usize] {
            Node::Num(_) => true,
            Node::Bin(Bin::Mul, a, b) => matches!(
                [a, b].map(|side| expr.nodes[side as usize]),
                [Node::MinusOne, Node::Num(_)]
            ),
            _ => false,
        };
        let plain = right.map_or(true, |(e, side)| {
            matches!(e.nodes[side as usize], Node::Obj(_))
        });
        if number && plain {
            self.unknown = true;
            return None;
        }
        for operand in [left, right].into_iter().flatten() {
            reader.collect(operand)?;
        }
        reader.sort_numbers();
        let mut read = |operand| match operand {
            Ok(tree) => reader.read(tree, 0, 0),
            Err(segment) => reader.segment(segment?),
        };
        let written = read(left).and_then(|left| {
            let right = read(right)?;
            left.sub(&right, &reading)?.reduced(&reading)
        });
        let FormulaReader {
            segments, unknown, ..
        } = reader;
        // The reference has no answer for a formula that is a constant other
        // than zero either.
        self.unknown |= unknown
            || (written.as_ref()).is_some_and(|d| d.poly.is_constant() && !d.poly.is_zero());
        let written = written.filter(|_| !self.unknown)?;
        let difference = &written.poly;
        let n = segments.len();
        if n == 0 || 2 * n > MAX_VARS {
            return None;
        }
        if difference.is_zero() {
            self.fixed_coordinates = self.fixed_coordinates.min(2);
            return Some(vec![written.poly]);
        }
        let mut ideal = vec![difference.clone()];
        for i in 0..n {
            let s = Poly::var(i).mul(&Poly::var(i), budget)?;
            let v = Poly::var(n + i).mul(&Poly::var(n + i), budget)?;
            ideal.push(s.sub(&v, budget)?);
        }
        let order = Order {
            split: n,
            vars: 2 * n,
        };
        let eliminated: Vec<Poly> = groebner::kept_basis(&ideal, &order, budget)?
            .into_iter()
            .filter(|p| !p.terms[0].0.uses_any(0..n))
            .collect();
        let [generator] = eliminated.as_slice() else {
            return None;
        };
        let mut map = vec![0; MAX_VARS];
        let mut extra = Vec::new();
        let mut variables = Vec::with_capacity(n);
        for (i, &FormulaSegment { ends: [a, b], .. }) in segments.iter().enumerate() {
            let v = self.new_var(false)?;
            map[n + i] = v;
            variables.push(v);
            let length = square_distance(self.point(a)?, self.point(b)?, budget)?;
            extra.push(
                Poly::var(v)
                    .mul(&Poly::var(v), budget)?
                    .sub(&length, budget)?,
            );
        }
        self.fixed_coordinates = self.fixed_coordinates.min(2);
        extra.push(generator.rename(&map));
        // The user's polynomial with the lengths in the place of the segments.
        let mut lengths = map.clone();
        lengths[..n].copy_from_slice(&map[n..2 * n]);
        let lengths = difference.rename(&lengths);
        let mut objects = Vec::with_capacity(n);
        for (segment, v) in segments.iter().zip(variables) {
            objects.push((v, segment.object));
        }
        let formula = Formula::new(lengths, objects);
        if formula.unreadable(extra.last()?, &written, budget)? {
            self.unknown = true;
            return None;
        }
        self.formula = Some(formula);
        Some(extra)
    }

    fn push_alternatives(&mut self, alternatives: Vec<Vec<Poly>>) {
        for alternative in alternatives {
            if let Some((thesis, rest)) = alternative.split_last() {
                for p in rest {
                    self.add(p.clone());
                }
                self.thesis.push(thesis.clone());
            }
        }
    }

    fn equal(&mut self, c: &Construction, a: Id, b: Id, budget: &Budget) -> Option<Vec<Vec<Poly>>> {
        match (c.kind(a), c.kind(b)) {
            (Kind::Point, Kind::Point) => {
                let (p, q) = (self.point(a)?, self.point(b)?);
                Some(vec![
                    vec![linear(&[(1, p[0]), (-1, q[0])])],
                    vec![linear(&[(1, p[1]), (-1, q[1])])],
                ])
            }
            (Kind::Line, Kind::Line) => {
                let (g, h) = (self.line(a)?, self.line(b)?);
                Some(vec![
                    vec![collinear([g[0], g[1]], [g[2], g[3]], [h[0], h[1]], budget)?],
                    vec![collinear([g[0], g[1]], [g[2], g[3]], [h[2], h[3]], budget)?],
                ])
            }
            (Kind::Circle, Kind::Circle) => {
                // A circle of radius zero is a single-point conic for the
                // reference; its equality test then has no translation.
                if !proper_circle(c, a) || !proper_circle(c, b) {
                    self.unknown = true;
                    return None;
                }
                let (k, l) = (self.circle(a)?, self.circle(b)?);
                let radius = |v: [usize; 4]| square_distance([v[0], v[1]], [v[2], v[3]], budget);
                Some(vec![
                    vec![square_distance([k[0], k[1]], [l[0], l[1]], budget)?],
                    vec![radius(k)?.sub(&radius(l)?, budget)?],
                ])
            }
            _ => None,
        }
    }

    /// The fixed coordinates: the first free point at (0, 0), the second at
    /// (0, 1), as many coordinates as allowed (`fixValues`).
    pub(super) fn substitutions(&self) -> Vec<(usize, i64)> {
        let values = [0, 0, 0, 1];
        self.free_points
            .iter()
            .take(2)
            .flat_map(|id| self.point_vars[id])
            .zip(values)
            .take(self.fixed_coordinates)
            .collect()
    }

    /// The product of `t*z - 1` over the thesis polynomials `t`, with a new
    /// variable `z`: it vanishes where some thesis polynomial does not.
    pub(super) fn negated_thesis(&self, budget: &Budget) -> Option<Poly> {
        if self.var_count >= self.budget_vars {
            return None;
        }
        let z = Poly::var(self.var_count);
        let mut product = Poly::constant(1);
        for t in &self.thesis {
            let factor = t.mul(&z, budget)?.sub(&Poly::constant(1), budget)?;
            product = product.mul(&factor, budget)?;
        }
        Some(product)
    }

    pub(super) fn thesis_factors(&self) -> Vec<Poly> {
        self.thesis.clone()
    }

    pub(super) fn is_free(&self, var: usize) -> bool {
        self.free_vars.get(var).copied().unwrap_or(false)
    }

    /// The variable count including the variable of the negated thesis.
    pub(super) fn total_vars(&self) -> usize {
        self.var_count + 1
    }
}

fn constant(value: Value) -> Outcome {
    match value {
        Value::Bool(true) => Outcome::True(Vec::new()),
        Value::Bool(false) => Outcome::False,
        _ => Outcome::Unknown,
    }
}

/// The objects `statement` depends on, in construction order.
fn predecessors(c: &Construction, statement: Id) -> Option<Vec<Id>> {
    let mut seen = BTreeSet::new();
    let mut stack = c.reads(statement);
    while let Some(id) = stack.pop() {
        if seen.insert(id) {
            if seen.len() > MAX_OBJECTS {
                return None;
            }
            stack.extend(c.reads(id));
        }
    }
    let mut ordered: Vec<_> = seen.into_iter().collect();
    ordered.sort_unstable_by_key(|&id| c.proof_rank(id));
    Some(ordered)
}

/// `sum c_i * v_i`.
pub(super) fn linear(terms: &[(i64, usize)]) -> Poly {
    let budget = Budget::new(u64::MAX);
    terms.iter().fold(Poly::zero(), |sum, &(k, v)| {
        sum.add(
            &Poly::var(v)
                .mul(&Poly::constant(k), &budget)
                .expect("unlimited budget"),
            &budget,
        )
        .expect("unlimited budget")
    })
}

fn v(index: usize) -> Poly {
    Poly::var(index)
}

/// `a1*b2 - a2*b1 + c1*(a2 - b2) - c2*(a1 - b1)`: zero when the three points
/// are collinear (`PPolynomial.collinear`).
pub(super) fn collinear(
    a: [usize; 2],
    b: [usize; 2],
    d: [usize; 2],
    budget: &Budget,
) -> Option<Poly> {
    let (a1, a2, b1, b2, c1, c2) = (v(a[0]), v(a[1]), v(b[0]), v(b[1]), v(d[0]), v(d[1]));
    a1.mul(&b2, budget)?
        .sub(&a2.mul(&b1, budget)?, budget)?
        .add(&c1.mul(&a2.sub(&b2, budget)?, budget)?, budget)?
        .sub(&c2.mul(&a1.sub(&b1, budget)?, budget)?, budget)
}

/// `(a1 - b1)*(c1 - d1) + (a2 - b2)*(c2 - d2)` for the lines AB and CD.
pub(super) fn perpendicular(g: [usize; 4], h: [usize; 4], budget: &Budget) -> Option<Poly> {
    let dx = v(g[0]).sub(&v(g[2]), budget)?;
    let dy = v(g[1]).sub(&v(g[3]), budget)?;
    let ex = v(h[0]).sub(&v(h[2]), budget)?;
    let ey = v(h[1]).sub(&v(h[3]), budget)?;
    dx.mul(&ex, budget)?.add(&dy.mul(&ey, budget)?, budget)
}

/// `(a1 - b1)*(c2 - d2) - (a2 - b2)*(c1 - d1)` for the lines AB and CD.
pub(super) fn parallel(g: [usize; 4], h: [usize; 4], budget: &Budget) -> Option<Poly> {
    let dx = v(g[0]).sub(&v(g[2]), budget)?;
    let dy = v(g[1]).sub(&v(g[3]), budget)?;
    let ex = v(h[0]).sub(&v(h[2]), budget)?;
    let ey = v(h[1]).sub(&v(h[3]), budget)?;
    dx.mul(&ey, budget)?.sub(&dy.mul(&ex, budget)?, budget)
}

pub(super) fn square_distance(a: [usize; 2], b: [usize; 2], budget: &Budget) -> Option<Poly> {
    let dx = v(a[0]).sub(&v(b[0]), budget)?;
    let dy = v(a[1]).sub(&v(b[1]), budget)?;
    dx.mul(&dx, budget)?.add(&dy.mul(&dy, budget)?, budget)
}

/// Whether the reference has no polynomials for a predecessor: its algorithm
/// or free object does not make any, or, for a conic that is no circle and a
/// circle given by its centre and a point, reads the equations that such a
/// circle does not have. Other circles have equations.
fn without_polynomials(c: &Construction, id: Id) -> bool {
    match c.def(id) {
        Def::Equation(_)
        | Def::Conic(ConicDef::Center(_))
        | Def::ConicPart(ConicPartDef::Center(_) | ConicPartDef::Focus { .. })
        | Def::Polygon(PolygonDef::Centroid(_))
        | Def::Transform(TransformDef::Dilate { .. })
        | Def::GeneralConic(GeneralConicDef::Dilate { .. })
        | Def::Point(PointDef::Closest { .. })
        | Def::Path(PathDef::InRegion { .. })
        | Def::Analysis(AnalysisDef::Root { .. }) => true,
        Def::Expr(d) => matches!(d.kind(), Kind::Function | Kind::List),
        Def::IntersectConics(d) => {
            let pair = [d.first, d.second];
            pair.iter()
                .any(|&k| matches!(c.def(k), Def::CircleThrough { .. }))
                && pair.iter().any(|&k| {
                    c.kind(k) == Kind::Conic
                        && c.conic(k)
                            .is_some_and(|conic| conic.ty != ConicType::Circle)
                })
        }
        _ => false,
    }
}

/// Whether the circle is a circle of positive radius now, which the
/// reference's `isCircle` tests.
fn proper_circle(c: &Construction, id: Id) -> bool {
    matches!(c.value(id), Value::Circle { r, .. } if r > 0.0 && r.is_finite())
}

/// `|PQ|^2 * t - 1`: P and Q differ.
fn distinct(p: [usize; 2], q: [usize; 2], t: usize, budget: &Budget) -> Option<Poly> {
    square_distance(p, q, budget)?
        .mul(&v(t), budget)?
        .sub(&Poly::constant(1), budget)
}

/// The points an object was drawn through, which lie on it by construction.
fn drawn_through(c: &Construction, object: Id) -> Vec<Id> {
    match c.def(object) {
        Def::Line(p, q) | Def::Segment(p, q) | Def::Vector(VectorDef::RayPoints(p, q)) => {
            vec![p, q]
        }
        Def::Perpendicular { through, .. } | Def::Parallel { through, .. } => vec![through],
        Def::CircleThrough { through, .. }
        | Def::GeneralConic(GeneralConicDef::FociPoint { through, .. }) => vec![through],
        Def::Conic(ConicDef::ThroughThree(p, q, r)) => vec![p, q, r],
        _ => Vec::new(),
    }
}

/// Whether `point` may lie on `object` by construction: a point it was
/// drawn through, a point on it as a path, or an intersection with it.
fn on_by_construction(c: &Construction, point: Id, object: Id) -> bool {
    if drawn_through(c, object).contains(&point) {
        return true;
    }
    match c.def(point) {
        Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => path == object,
        Def::IntersectLines(..)
        | Def::IntersectLineCircle { .. }
        | Def::IntersectCircles { .. }
        | Def::IntersectConics(_)
        | Def::IntersectLineConic(_)
        | Def::IntersectBoundary(_)
        | Def::ConicPart(_) => c.reads(point).contains(&object),
        _ => false,
    }
}

pub(crate) fn symbolic_intersection(c: &Construction, id: Id) -> Option<([Id; 2], bool)> {
    let of_conic =
        matches!(c.def(id), Def::IntersectLineConic(d) if c.kind(d.conic) == Kind::Conic);
    circle_output(c, id).filter(|_| !of_conic)
}

/// An output of a line or circle and a circle, or a conic that may be a
/// circle at present: the pair, and whether it was asked for by its index.
fn circle_output(c: &Construction, id: Id) -> Option<([Id; 2], bool)> {
    let (pair, output) = match c.def(id) {
        Def::IntersectLineCircle { line, circle, .. } => return Some(([line, circle], true)),
        Def::IntersectCircles { c1, c2, .. } => return Some(([c1, c2], true)),
        Def::IntersectLineConic(d)
            if matches!(c.kind(d.line), Kind::Line | Kind::Segment | Kind::Ray)
                && matches!(c.kind(d.conic), Kind::Circle | Kind::Conic) =>
        {
            ([d.line, d.conic], d.output)
        }
        Def::IntersectConics(d)
            if c.kind(d.first) == Kind::Circle && c.kind(d.second) == Kind::Circle =>
        {
            ([d.first, d.second], d.output)
        }
        _ => return None,
    };
    match output {
        Output::Slot(0 | 1) => Some((pair, false)),
        Output::Index(0 | 1) => Some((pair, true)),
        _ => None,
    }
}

/// The shared adapter keeps one distinctness equation if any output was
/// translated before. A hidden helper's common-point exclusion overwrites
/// that equation and leaves a null entry in its place.
fn intersection_constraint(
    c: &Construction,
    id: Id,
    [first, second]: [Id; 2],
    indexed: bool,
    budget: &Budget,
    intersections: &IntersectionTranslations,
) -> Option<IntersectionConstraint> {
    budget.charge(c.child_count(first) + 1)?;
    let mut labelled = false;
    let mut earlier = None;
    for other in c.children(first).filter(|&other| other != id) {
        if let Some((pair, other_indexed)) = circle_output(c, other) {
            if pair == [first, second] || pair == [second, first] {
                labelled |= !other_indexed
                    && intersections
                        .replay_rank
                        .is_none_or(|rank| c.proof_rank(other) < rank);
                if intersections.constraints.contains_key(&other) {
                    earlier = Some(other);
                }
            }
        }
    }
    let shared = if indexed && !labelled {
        shared_point(c, id, first, second, c.kind(first) == Kind::Circle, budget)?
    } else {
        None
    };
    Some(match (earlier, shared) {
        (Some(_), Some(_)) => IntersectionConstraint::MissingEquation,
        (Some(other), None) => IntersectionConstraint::DistinctOutput(other),
        (None, Some(shared)) => IntersectionConstraint::ExcludedPoint(shared),
        (None, None) => IntersectionConstraint::None,
    })
}

/// The common point excluded by a hidden intersection algorithm. The
/// line/circle adapter takes the first incident point. The circle pair
/// adapter applies the exclusion only when exactly one point is shared.
pub(crate) fn shared_point(
    c: &Construction,
    id: Id,
    a: Id,
    b: Id,
    two_circles: bool,
    budget: &Budget,
) -> Option<Option<Id>> {
    let on_a = drawn_through(c, a);
    let on_b = drawn_through(c, b);
    budget.charge((on_a.len() + on_b.len() + c.child_count(a) + c.child_count(b)) * 4 + 1)?;
    let candidates = on_b
        .into_iter()
        .chain(c.children(b))
        .chain(on_a)
        .chain(c.children(a));
    let before = c.proof_rank(id);
    let mut shared = candidates.filter(|&p| {
        c.proof_rank(p) < before
            && c.kind(p) == Kind::Point
            && !circle_output(c, p).is_some_and(|(pair, _)| pair == [a, b] || pair == [b, a])
            && on_by_construction(c, p, a)
            && on_by_construction(c, p, b)
    });
    let first = shared.next();
    if two_circles && shared.any(|p| Some(p) != first) {
        return Some(None);
    }
    Some(first)
}

/// `|AO|^2 - |OB|^2`.
fn equidistant(a: [usize; 2], o: [usize; 2], b: [usize; 2], budget: &Budget) -> Option<Poly> {
    square_distance(a, o, budget)?.sub(&square_distance(o, b, budget)?, budget)
}

/// The determinant with rows `(x, y, x^2 + y^2, 1)` of the four points.
fn concyclic(points: [[usize; 2]; 4], budget: &Budget) -> Option<Poly> {
    let rows = points
        .iter()
        .map(|p| {
            let (x, y) = (v(p[0]), v(p[1]));
            let square = x.mul(&x, budget)?.add(&y.mul(&y, budget)?, budget)?;
            Some([x, y, square, Poly::constant(1)])
        })
        .collect::<Option<Vec<_>>>()?;
    determinant(&rows, budget)
}

/// Laplace expansion along the first row.
fn determinant(rows: &[[Poly; 4]], budget: &Budget) -> Option<Poly> {
    let minor = |skip: usize, rows: &[[Poly; 4]]| -> Vec<Vec<Poly>> {
        rows[1..]
            .iter()
            .map(|r| {
                r.iter()
                    .enumerate()
                    .filter(|&(k, _)| k != skip)
                    .map(|(_, p)| p.clone())
                    .collect()
            })
            .collect()
    };
    let mut total = Poly::zero();
    for k in 0..4 {
        let m = det_n(&minor(k, rows), budget)?;
        let term = rows[0][k].mul(&m, budget)?;
        total = if k % 2 == 0 {
            total.add(&term, budget)?
        } else {
            total.sub(&term, budget)?
        };
    }
    Some(total)
}

fn det_n(m: &[Vec<Poly>], budget: &Budget) -> Option<Poly> {
    if m.len() == 1 {
        return Some(m[0][0].clone());
    }
    let mut total = Poly::zero();
    for k in 0..m.len() {
        let minor: Vec<Vec<Poly>> = m[1..]
            .iter()
            .map(|r| {
                r.iter()
                    .enumerate()
                    .filter(|&(j, _)| j != k)
                    .map(|(_, p)| p.clone())
                    .collect()
            })
            .collect();
        let term = m[0][k].mul(&det_n(&minor, budget)?, budget)?;
        total = if k % 2 == 0 {
            total.add(&term, budget)?
        } else {
            total.sub(&term, budget)?
        };
    }
    Some(total)
}

/// A segment of a formula and its endpoints.
struct FormulaSegment {
    object: Id,
    ends: [Id; 2],
}

/// A formula over segments as a fraction.
struct Fraction {
    numerator: Poly,
    /// The constant factor of the denominator.
    scale: Poly,
    /// The other factors of the denominator.
    factors: Vec<Poly>,
}

impl Fraction {
    fn new(numerator: Poly) -> Self {
        Self {
            numerator,
            scale: Poly::constant(1),
            factors: Vec::new(),
        }
    }

    /// A decimal as the fraction its digits stand for
    /// (`StringTemplate.convertScientificNotationGiac`). π and e, which the
    /// tree keeps as numbers, are none, nor is a number with more digits
    /// than a `double` holds.
    fn decimal(value: f64) -> Option<Self> {
        const MAX_DIGITS: usize = 15;
        if [std::f64::consts::PI, std::f64::consts::E].contains(&value.abs()) {
            return None;
        }
        let text = value.to_string();
        let (whole, decimals) = text.split_once('.').unwrap_or((&text, ""));
        let digits = format!("{whole}{decimals}");
        let significant = digits.trim_start_matches(['-', '0']);
        if significant.len() > MAX_DIGITS || decimals.len() > MAX_DIGITS {
            return None;
        }
        Some(Self {
            scale: Poly::constant(10i64.pow(decimals.len() as u32)),
            ..Self::new(Poly::constant(digits.parse().ok()?))
        })
    }

    fn denominator(&self, budget: &Budget) -> Option<Poly> {
        self.factors
            .iter()
            .try_fold(self.scale.clone(), |product, f| product.mul(f, budget))
    }

    /// The fraction with this numerator over the denominators of both.
    fn over(self, other: &Self, numerator: Poly, budget: &Budget) -> Option<Self> {
        const MAX_FACTORS: usize = 32;
        let scale = self.scale.mul(&other.scale, budget)?;
        let mut factors = self.factors;
        factors.extend_from_slice(&other.factors);
        // Repeated powers of constants would grow without end.
        let small = |p: &Poly| p.terms.iter().all(|(_, k)| k.to_i128().is_some());
        (factors.len() <= MAX_FACTORS && small(&scale) && small(&numerator)).then_some(Self {
            numerator,
            scale,
            factors,
        })
    }

    fn add(self, other: &Self, budget: &Budget) -> Option<Self> {
        let numerator = self
            .numerator
            .mul(&other.denominator(budget)?, budget)?
            .add(
                &other.numerator.mul(&self.denominator(budget)?, budget)?,
                budget,
            )?;
        self.over(other, numerator, budget)
    }

    fn sub(self, other: &Self, budget: &Budget) -> Option<Self> {
        let negative = Self {
            numerator: other.numerator.neg(),
            scale: other.scale.clone(),
            factors: other.factors.clone(),
        };
        self.add(&negative, budget)
    }

    fn mul(self, other: &Self, budget: &Budget) -> Option<Self> {
        let numerator = self.numerator.mul(&other.numerator, budget)?;
        self.over(other, numerator, budget)
    }

    /// One over a fraction that is not zero.
    fn inverse(self, budget: &Budget) -> Option<Self> {
        let mut inverse = Self::new(self.denominator(budget)?);
        if self.numerator.is_constant() {
            inverse.scale = self.numerator;
        } else {
            inverse.factors.push(self.numerator);
        }
        Some(inverse)
    }

    /// The numerator without the factors it shares with the denominator,
    /// which the reference's CAS cancels: `s / (t - u) == t / (t - u)` is
    /// `s == t`. `None` when a factor of the denominator may share only a
    /// part with it.
    fn reduced(self, budget: &Budget) -> Option<Difference> {
        let mut poly = self.numerator;
        let mut scale = constant_value(&self.scale)?;
        let mut denominator = false;
        let quotient = !self.factors.is_empty();
        if poly.is_zero() {
            scale = 1;
        } else {
            for mut factor in self.factors {
                for i in 0..MAX_VARS {
                    let common = |p: &Poly| p.terms.iter().all(|(m, _)| m.0[i] != 0);
                    while common(&factor) {
                        factor = factor.divide(&Poly::var(i), budget)?;
                        if common(&poly) {
                            poly = poly.divide(&Poly::var(i), budget)?;
                        } else {
                            denominator = true;
                        }
                    }
                }
                scale = scale.checked_mul(factor.content().to_i128()?)?;
                factor = factor.primitive();
                match poly.divide(&factor, budget) {
                    Some(quotient) => poly = quotient,
                    // A linear factor has no parts.
                    None if factor.degree() == 1 => denominator = true,
                    None => return None,
                }
            }
        }
        // The elimination of a formula with a segment in a denominator leaves
        // a positive sign, also when the denominator cancels.
        let negative = if quotient {
            (poly.terms.first()).is_some_and(|(_, k)| k.is_negative())
        } else {
            scale < 0
        };
        if negative {
            poly = poly.neg();
        }
        let fractional = poly.content().to_i128()? % scale != 0;
        Some(Difference {
            poly,
            denominator,
            fractional,
        })
    }
}

/// The value of a constant polynomial.
fn constant_value(p: &Poly) -> Option<i128> {
    match p.terms.as_slice() {
        [] => Some(0),
        [(m, k)] if m.is_one() => k.to_i128(),
        _ => None,
    }
}

/// Whether two parts of a formula are written the same.
fn same_tree(nodes: &[Node], a: u32, b: u32) -> bool {
    match (nodes[a as usize], nodes[b as usize]) {
        (Node::Bin(p, a, b), Node::Bin(q, c, d)) => {
            p == q && same_tree(nodes, a, c) && same_tree(nodes, b, d)
        }
        (m, n) => m == n,
    }
}

/// The expression of a number that depends on objects
/// (`AlgoDependentNumber`), and its root.
fn arithmetic(c: &Construction, id: Id) -> Option<(&crate::expr::Entry, u32)> {
    match c.def(id) {
        Def::Expr(d) if d.kind() == Kind::Number => {
            let expr = crate::expr::source_entry(c, d);
            (!crate::expr::entry_parents(expr).is_empty()).then_some((expr, expr.root))
        }
        _ => None,
    }
}

/// Reads the operands of a formula over segments, numbers, `+`, `-`, `*`,
/// `/` and whole powers, with segment `i` as variable `i`.
struct FormulaReader<'a> {
    c: &'a Construction,
    budget: &'a Budget,
    /// The named numbers of the formula in the order of their labels, in
    /// which the reference puts the expression of each in its place, once.
    numbers: Vec<Id>,
    segments: Vec<FormulaSegment>,
    /// Whether the reference has no answer for the formula.
    unknown: bool,
}

impl FormulaReader<'_> {
    /// Collects the named numbers of an operand.
    fn collect(&mut self, (expr, root): (&crate::expr::Entry, u32)) -> Option<()> {
        let mut stack = vec![root];
        while let Some(index) = stack.pop() {
            self.budget.charge(1)?;
            match expr.nodes[index as usize] {
                Node::Bin(_, a, b) => stack.extend([a, b]),
                Node::Obj(id) if self.c.kind(id) == Kind::Number && !self.numbers.contains(&id) => {
                    self.numbers.push(id);
                }
                _ => {}
            }
        }
        Some(())
    }

    fn sort_numbers(&mut self) {
        let c = self.c;
        self.numbers
            .sort_by(|&a, &b| c.label(a).encode_utf16().cmp(c.label(b).encode_utf16()));
        // The reference's prover stops at a number without an expression: a
        // free one, a distance or the result of another command.
        self.unknown = self.numbers.iter().any(|&id| arithmetic(c, id).is_none());
    }

    /// The fraction at node `index` of `expr`, in which the first `replaced`
    /// numbers are in their places already. Two operands are the same
    /// variable only if they are the same segment object, as the reference
    /// collects segment objects.
    fn read(
        &mut self,
        (expr, index): (&crate::expr::Entry, u32),
        replaced: usize,
        depth: usize,
    ) -> Option<Fraction> {
        const MAX_DEPTH: usize = 32;
        const MAX_POWER: i128 = 8;
        if depth > MAX_DEPTH {
            return None;
        }
        let budget = self.budget;
        budget.charge(1)?;
        match expr.nodes[index as usize] {
            Node::Num(v) => Fraction::decimal(v),
            Node::MinusOne => Some(Fraction::new(Poly::constant(-1))),
            Node::Bin(op @ (Bin::Add | Bin::Sub | Bin::Mul | Bin::Div), a, b) => {
                // The reference's CAS reads `u / u` as 1 at once.
                let one = op == Bin::Div && same_tree(&expr.nodes, a, b);
                let a = self.read((expr, a), replaced, depth + 1)?;
                let b = self.read((expr, b), replaced, depth + 1)?;
                match op {
                    Bin::Add => a.add(&b, budget),
                    Bin::Sub => a.sub(&b, budget),
                    Bin::Mul => a.mul(&b, budget),
                    _ if b.numerator.is_zero() => {
                        self.unknown = true;
                        None
                    }
                    _ if one => Some(Fraction::new(Poly::constant(1))),
                    _ => a.mul(&b.inverse(budget)?, budget),
                }
            }
            Node::Bin(Bin::Pow, a, b) => {
                let base = self.read((expr, a), replaced, depth + 1)?;
                let exponent = self.read((expr, b), replaced, depth + 1)?;
                let power = constant_value(&exponent.numerator)?;
                let scale = constant_value(&exponent.scale)?;
                if !exponent.factors.is_empty()
                    || power % scale != 0
                    || (power / scale).abs() > MAX_POWER
                    || (power / scale <= 0 && base.numerator.is_zero())
                {
                    return None;
                }
                // The reference writes such a power as a root, which it cannot
                // read back.
                if matches!(expr.nodes[b as usize], Node::Bin(Bin::Div, ..)) {
                    self.unknown = true;
                    return None;
                }
                let mut result = Fraction::new(Poly::constant(1));
                for _ in 0..(power / scale).abs() {
                    result = result.mul(&base, budget)?;
                }
                if power / scale < 0 {
                    result = result.inverse(budget)?;
                }
                Some(result)
            }
            Node::Obj(id) if self.c.kind(id) == Kind::Number => {
                let place = self.numbers.iter().position(|&n| n == id);
                let Some(place) = place.filter(|&place| place >= replaced) else {
                    // The reference does not come back to this number.
                    self.unknown = true;
                    return None;
                };
                self.read(arithmetic(self.c, id)?, place + 1, depth + 1)
            }
            Node::Obj(id) => match self.c.def(id) {
                Def::Segment(..) => self.segment(id),
                _ => None,
            },
            // A distance inside the formula is a number without an
            // expression too. A root operand is handled by `formula`.
            Node::Cmd(Def::Distance(..), _) => {
                self.unknown = true;
                None
            }
            _ => None,
        }
    }

    fn segment(&mut self, object: Id) -> Option<Fraction> {
        let (a, b) = self.c.side_endpoints(object)?;
        let ends = [a, b];
        if ends.iter().any(|&p| self.c.kind(p) != Kind::Point) {
            return None;
        }
        // The reference's CAS cannot read a name with an index in braces.
        self.unknown |= self.c.label(object).contains('{');
        let known = self.segments.iter().position(|s| s.object == object);
        let place = known.unwrap_or(self.segments.len());
        if known.is_none() {
            // Each segment needs a second variable for its length.
            if 2 * (place + 1) > MAX_VARS {
                return None;
            }
            self.segments.push(FormulaSegment { object, ends });
        }
        Some(Fraction::new(Poly::var(place)))
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn intersection_cache_bounds_construction_wide_invalidation() {
        let mut cache = IntersectionTranslations::default();
        for index in 0..=4096 {
            let _ = cache.insert(Id(index), IntersectionConstraint::None);
        }
        assert_eq!(cache.checkpoint(), 4096);
        assert_eq!(cache.constraints.len() + cache.order.len(), 8192);
        assert!(cache.constraints.contains_key(&Id(0)));
        assert!(!cache.constraints.contains_key(&Id(4096)));
    }
}
