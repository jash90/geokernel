// The construction rules follow reference commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/CmdLocusEquation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoCirclePointRadius.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDistancePoints.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoLocusEquation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoEnvelope.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/ProverBotanasMethod.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/adapters/PointOnPathAdapter.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use std::collections::{BTreeMap, BTreeSet};

use crate::algo::arc::ArcDef;
use crate::algo::conic::{is_equal, ConicDef};
use crate::algo::lines::LineDef;
use crate::algo::path::PathDef;
use crate::algo::point::PointDef;
use crate::algo::prover::{shared_point, symbolic_intersection, Budget};
use crate::algo::vector::VectorDef;
use crate::cas::{
    eliminate_plane, project_eliminated, rounded_numerator, PlanePolynomial as Polynomial, Poly,
    Rat, Work, PLANE_X, PLANE_Y,
};
use crate::expr::equation::implicit::Coefficients;
use crate::{Construction, Def, Id, Kind, LocusDef, Value};

type Point = [Polynomial; 2];
type Line = [Polynomial; 3];
const MAX_DEPTH: usize = 64;
const NEG_ONE: Rat = Rat { num: -1, den: 1 };
const SATURATION: usize = 0;
const MOVER_X: usize = 1;
const MOVER_Y: usize = 2;
const MIN_PRECISION: i64 = 10_000;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Definition {
    Traced { point: Id, mover: Id },
    Condition { boolean: Id, mover: Id },
    Envelope { path: Id, mover: Id },
}

impl Definition {
    pub(crate) fn parse(c: &Construction, args: &[&str]) -> Result<Self, String> {
        let named = |arg| {
            c.id(arg)
                .ok_or_else(|| format!("expected a named object, got `{arg}`"))
        };
        match *args {
            [locus] => {
                let locus = named(locus)?;
                match c.def(locus) {
                    Def::Locus(LocusDef::Path { point, mover }) => Self::traced(c, point, mover),
                    _ => Err("LocusEquation needs a point-path locus".into()),
                }
            }
            [source, mover] => {
                let source = named(source)?;
                let mover = named(mover)?;
                if c.kind(mover) != Kind::Point {
                    return Err("LocusEquation needs a moving point".into());
                }
                match c.kind(source) {
                    Kind::Point => Self::traced(c, source, mover),
                    Kind::Boolean => {
                        if mover_path(c, mover).is_some()
                            || matches!(c.def(mover), Def::FreePoint { .. })
                        {
                            Ok(Self::Condition {
                                boolean: source,
                                mover,
                            })
                        } else {
                            Err("LocusEquation needs a free point or a point on a path".into())
                        }
                    }
                    _ => Err("LocusEquation needs a traced point or a Boolean condition".into()),
                }
            }
            _ => Err("LocusEquation needs a locus or two arguments".into()),
        }
    }

    fn traced(c: &Construction, point: Id, mover: Id) -> Result<Self, String> {
        if mover_path(c, mover).is_none() || mover_path(c, point).is_some() {
            return Err("LocusEquation needs a tracer without a path and a mover on a path".into());
        }
        let mut geometry = Geometry::new(c, mover, coordinates(MOVER_X, MOVER_Y));
        match geometry.depends(point, 0) {
            Some(false) => Err("the traced point must depend on the mover".into()),
            _ => Ok(Self::Traced { point, mover }),
        }
    }

    pub(crate) fn parse_envelope(c: &Construction, args: &[&str]) -> Result<Self, String> {
        let path_kind = |id| {
            matches!(
                c.kind(id),
                Kind::Line
                    | Kind::Ray
                    | Kind::Segment
                    | Kind::Circle
                    | Kind::Conic
                    | Kind::Arc
                    | Kind::Sector
                    | Kind::PolyLine
                    | Kind::Polygon
                    | Kind::Function
                    | Kind::Curve
                    | Kind::ImplicitCurve
                    | Kind::Locus
                    | Kind::List
            )
        };
        if let [path, mover] = *args {
            if let (Some(path), Some(mover)) = (c.id(path).filter(|&id| path_kind(id)), c.id(mover))
            {
                if c.kind(mover) == Kind::Point {
                    return Ok(Self::Envelope { path, mover });
                }
            }
        }
        Err("Envelope needs a named path and a named moving point".into())
    }

    pub(crate) fn parents(self, c: &Construction) -> Option<Box<[Id]>> {
        let roots = match self {
            Self::Traced { point, mover } => [point, mover],
            Self::Condition { boolean, mover } => [boolean, mover],
            Self::Envelope { path, mover } => [path, mover],
        };
        construction_parents(c, roots)
    }

    pub(crate) fn input_key(self, c: &Construction, parents: &[Id]) -> Option<Vec<[u64; 3]>> {
        let mover = match self {
            Self::Traced { mover, .. }
            | Self::Condition { mover, .. }
            | Self::Envelope { mover, .. } => mover,
        };
        let carrier = if matches!(self, Self::Traced { .. } | Self::Envelope { .. }) {
            mover_path(c, mover)
        } else {
            None
        };
        parents
            .iter()
            .copied()
            .filter(|&id| {
                id != mover
                    && (c.def(id).is_free() || mover_path(c, id).is_some() || carrier == Some(id))
            })
            .map(|id| {
                let value = c.value(id);
                let values = match value {
                    Value::Undefined => [f64::NAN; 3],
                    Value::Bool(value) => [f64::from(value), 0.0, 0.0],
                    Value::Point { x, y } | Value::Vector { x, y } => [x, y, 0.0],
                    Value::Number(value) => [value, 0.0, 0.0],
                    Value::Circle { cx, cy, r } => [cx, cy, r],
                    Value::Segment { x1, y1, x2, y2 } => [y1 - y2, x2 - x1, x1 * y2 - y1 * x2],
                    Value::Line { .. } => {
                        let (a, b, d) = value.unit_line()?;
                        [a, b, d]
                    }
                    _ => return None,
                };
                // The default algebra descriptions display two decimal places.
                Some(values.map(|v| ((v * 100.0).round_ties_even() + 0.0).to_bits()))
            })
            .collect()
    }

    /// The curve, read from `last` when the system is the one it solved.
    /// An update that leaves the system as it was eliminates nothing, also
    /// after an elimination that gave up.
    pub(crate) fn coefficients(
        self,
        c: &Construction,
        parents: &[Id],
        last: &mut Option<Box<Solved>>,
    ) -> Option<Coefficients> {
        let System {
            equations,
            precision,
            large,
            work,
        } = self.system(c, parents)?;
        if let Some(solved) = last {
            if solved.precision == precision
                && solved.large == large
                && solved.equations == equations
            {
                return solved.coefficients.clone();
            }
        }
        let coefficients = project(&equations, precision, large, work).and_then(coefficients_from);
        *last = Some(Box::new(Solved {
            equations,
            precision,
            large,
            coefficients: coefficients.clone(),
        }));
        coefficients
    }

    /// The reference translates the hypotheses before calling the
    /// dependent Boolean adapter, which replaces its distance operands.
    pub(crate) fn reaches_condition_adapter(c: &Construction, boolean: Id, mover: Id) -> bool {
        let Some((_, operands)) = crate::expr::comparison(c, boolean) else {
            return false;
        };
        let mut geometry = Geometry::new(c, mover, coordinates(PLANE_X, PLANE_Y));
        geometry.implicit = true;
        if let Some(path) = mover_path(c, mover) {
            if geometry.path(path, &geometry.position.clone(), 0).is_none() {
                return false;
            }
        }
        operands.into_iter().all(|operand| match operand {
            crate::expr::Operand::Segment(points) => points
                .into_iter()
                .all(|point| geometry.point(point, 0).is_some()),
            _ => true,
        })
    }

    fn system<'a>(self, c: &'a Construction, parents: &[Id]) -> Option<System<'a>> {
        let output = coordinates(PLANE_X, PLANE_Y);
        let mut system;
        match self {
            Self::Traced { point, mover } => {
                let path = mover_path(c, mover)?;
                system = Geometry::new(c, mover, coordinates(MOVER_X, MOVER_Y));
                let driver = system.driver(path, parents)?;
                let has_driver = !driver.is_zero();
                system.equations.push(driver);
                system.trace(point, &output, 0)?;
                if has_driver {
                    system.exclude_coincidences(path, parents)?;
                }
            }
            Self::Condition { boolean, mover } => {
                system = Geometry::new(c, mover, output);
                system.implicit = true;
                let condition = system.condition(boolean)?;
                system.equations.push(condition);
                if let Some(path) = mover_path(c, mover) {
                    let driver = system.path(path, &system.position.clone(), 0)?;
                    system.equations.push(driver);
                }
            }
            Self::Envelope { path, mover } => {
                let driver_path = mover_path(c, mover)?;
                system = Geometry::new(c, mover, coordinates(MOVER_X, MOVER_Y));
                if !system.depends(path, 0)? {
                    return None;
                }
                system.envelope(path, driver_path, parents, &output)?;
            }
        }
        let Geometry {
            equations,
            precision,
            large,
            work,
            ..
        } = system;
        Some(System {
            equations,
            precision,
            large,
            work,
        })
    }
}

/// The equations of a locus or an envelope.
struct System<'a> {
    equations: Vec<Polynomial>,
    precision: i64,
    /// See [`Geometry::large`].
    large: bool,
    work: Work<'a>,
}

/// The system of the last elimination and the curve it gave, if any.
#[derive(Clone, Debug)]
pub(crate) struct Solved {
    equations: Vec<Polynomial>,
    precision: i64,
    large: bool,
    coefficients: Option<Coefficients>,
}

/// The curve of a system. A `large` one beyond the small solver's limits is
/// eliminated by the prover's basis.
fn project(
    equations: &[Polynomial],
    precision: i64,
    large: bool,
    mut work: Work<'_>,
) -> Option<Poly> {
    if let Some(plane) = eliminate_plane(equations, &mut work) {
        return project_eliminated(plane, precision, &mut work);
    }
    if !large {
        return None;
    }
    let plane = super::large::eliminate(equations)?;
    project_eliminated(plane, precision, &mut Work::new(&|_| true))
}

/// The common work of one construction rule that reads the children of its
/// inputs.
const CHILDREN_WORK: u64 = 100_000;

/// A symbolic equation can change while every displayed output of an
/// intermediate construction step stays the same.
fn construction_parents(c: &Construction, roots: [Id; 2]) -> Option<Box<[Id]>> {
    const MAX_EDGES: usize = 4096;
    let mut pending = roots.to_vec();
    let mut seen = BTreeSet::new();
    let mut remaining = MAX_EDGES;
    while let Some(id) = pending.pop() {
        remaining = remaining.checked_sub(1)?;
        if seen.insert(id) {
            let def = c.def(id);
            let parents = if matches!(def, Def::Locus(_)) {
                def.parents().as_slice().to_vec()
            } else {
                c.read_ids(&def)
            };
            if parents.len() > remaining.saturating_sub(pending.len()) {
                return None;
            }
            pending.extend(parents);
        }
    }
    Some(seen.into_iter().collect())
}

fn mover_path(c: &Construction, mover: Id) -> Option<Id> {
    match c.def(mover) {
        Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => Some(path),
        _ => None,
    }
}

fn coordinates(x: usize, y: usize) -> Point {
    [Polynomial::variable(x), Polynomial::variable(y)]
}

fn coefficients_from(polynomial: Poly) -> Option<Coefficients> {
    let (nx, ny) = polynomial
        .0
        .keys()
        .fold((0, 0), |(nx, ny), &[x, y, _]| (nx.max(x), ny.max(y)));
    let mut matrix = vec![vec![0.0; usize::from(ny) + 1]; usize::from(nx) + 1];
    for ([x, y, _], coefficient) in polynomial.0 {
        matrix[usize::from(x)][usize::from(y)] = coefficient.to_f64();
    }
    Some(matrix)
}

struct Geometry<'a> {
    c: &'a Construction,
    mover: Id,
    position: Point,
    precision: i64,
    dependencies: BTreeMap<Id, bool>,
    points: BTreeMap<Id, Point>,
    radii: BTreeMap<Id, Polynomial>,
    equations: Vec<Polynomial>,
    /// The translated outputs of intersections with the inputs of each.
    outputs: Vec<([Id; 2], Point)>,
    next_variable: usize,
    implicit: bool,
    /// The system has an equation that soon exceeds the small solver: two
    /// points kept apart, or a conic read as the mover's path.
    large: bool,
    work: Work<'a>,
}

impl<'a> Geometry<'a> {
    fn new(c: &'a Construction, mover: Id, position: Point) -> Self {
        let [.., xscale, yscale] = c.view();
        Self {
            c,
            mover,
            position,
            precision: (xscale.min(yscale) as i64).max(MIN_PRECISION),
            dependencies: BTreeMap::new(),
            points: BTreeMap::new(),
            radii: BTreeMap::new(),
            equations: Vec::new(),
            outputs: Vec::new(),
            next_variable: MOVER_Y + 1,
            implicit: false,
            large: false,
            work: Work::new(&|_| true),
        }
    }

    fn depends(&mut self, id: Id, depth: usize) -> Option<bool> {
        self.visit(depth)?;
        if id == self.mover {
            return Some(true);
        }
        if let Some(&depends) = self.dependencies.get(&id) {
            return Some(depends);
        }
        if id.0 < self.mover.0 {
            return Some(false);
        }
        let parents = self.c.read_ids(&self.c.def(id));
        self.work.spend(parents.len())?;
        let mut depends = false;
        for parent in parents {
            if self.depends(parent, depth + 1)? {
                depends = true;
                break;
            }
        }
        self.dependencies.insert(id, depends);
        Some(depends)
    }

    fn visit(&mut self, depth: usize) -> Option<()> {
        if depth >= MAX_DEPTH {
            return None;
        }
        self.work.spend(1)
    }

    fn constant(&self, value: f64) -> Option<Polynomial> {
        let (numerator, denominator) = if value.fract() == 0.0 {
            (rounded_numerator(value, 1)?, 1)
        } else {
            (rounded_numerator(value, self.precision)?, self.precision)
        };
        Some(Polynomial::constant(Rat::new(
            numerator,
            i128::from(denominator),
        )?))
    }

    fn auxiliary(&mut self) -> Option<Polynomial> {
        if self.next_variable >= PLANE_X {
            return None;
        }
        let index = self.next_variable;
        self.next_variable += 1;
        Some(Polynomial::variable(index))
    }

    fn point(&mut self, id: Id, depth: usize) -> Option<Point> {
        self.visit(depth)?;
        if id == self.mover {
            return Some(self.position.clone());
        }
        if matches!(self.c.def(id), Def::FreePoint { .. }) {
            let (x, y) = self.c.point(id)?;
            return Some([self.constant(x)?, self.constant(y)?]);
        }
        if let Some(point) = self.points.get(&id) {
            return Some(point.clone());
        }
        match self.c.def(id) {
            Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => {
                self.fixed_path_point(id, path, depth + 1)
            }
            Def::Midpoint(a, b) => self.midpoint(a, b, depth + 1),
            Def::Conic(ConicDef::MidpointSegment(segment)) => {
                let Def::Segment(a, b) = self.c.def(segment) else {
                    return None;
                };
                self.midpoint(a, b, depth + 1)
            }
            _ if self.intersection_paths(id).is_some() => {
                let point = [self.auxiliary()?, self.auxiliary()?];
                self.trace(id, &point, depth + 1)?;
                self.points.insert(id, point.clone());
                Some(point)
            }
            _ => None,
        }
    }

    fn fixed_path_point(&mut self, id: Id, path: Id, depth: usize) -> Option<Point> {
        let (x, y) = self.c.point(id)?;
        let fixed_axis = if let Some((_, b, _)) = self.c.raw_carrier(path) {
            Some(usize::from(b == 0.0))
        } else if self.implicit {
            self.c
                .circle(path)
                .map(|(cx, _, _)| usize::from((x - cx).abs() < crate::tol::STANDARD_PRECISION))
        } else {
            None
        };
        let Some(axis) = fixed_axis else {
            return Some([self.constant(x)?, self.constant(y)?]);
        };
        // Round the coordinate along the path. The carrier equation determines
        // the other coordinate and keeps the point incident after rounding.
        let fixed = self.constant([x, y][axis])?;
        let free = self.auxiliary()?;
        let point = if axis == 0 {
            [fixed, free]
        } else {
            [free, fixed]
        };
        let incidence = self.path(path, &point, depth)?;
        self.equations.push(incidence);
        self.points.insert(id, point.clone());
        Some(point)
    }

    fn midpoint(&mut self, a: Id, b: Id, depth: usize) -> Option<Point> {
        let [ax, ay] = self.point(a, depth)?;
        let [bx, by] = self.point(b, depth)?;
        let half = Polynomial::constant(Rat { num: 1, den: 2 });
        Some([
            ax.add_scaled(&bx, Rat::ONE, &mut self.work)?
                .product(&half, &mut self.work)?,
            ay.add_scaled(&by, Rat::ONE, &mut self.work)?
                .product(&half, &mut self.work)?,
        ])
    }

    fn subtract(&mut self, left: Polynomial, right: &Polynomial) -> Option<Polynomial> {
        left.add_scaled(right, NEG_ONE, &mut self.work)
    }

    fn squared_distance(&mut self, [ax, ay]: Point, [bx, by]: &Point) -> Option<Polynomial> {
        let x = self.subtract(ax, bx)?;
        let y = self.subtract(ay, by)?;
        let xx = x.product(&x, &mut self.work)?;
        let yy = y.product(&y, &mut self.work)?;
        xx.add_scaled(&yy, Rat::ONE, &mut self.work)
    }

    fn line(&mut self, id: Id, depth: usize) -> Option<Line> {
        self.visit(depth)?;
        match self.c.def(id) {
            Def::Line(a, b) | Def::Segment(a, b) | Def::Vector(VectorDef::RayPoints(a, b)) => {
                let [ax, ay] = self.point(a, depth + 1)?;
                let [bx, by] = self.point(b, depth + 1)?;
                let a = self.subtract(ay.clone(), &by)?;
                let b = self.subtract(bx.clone(), &ax)?;
                let c = ax.product(&by, &mut self.work)?;
                let d = ay.product(&bx, &mut self.work)?;
                Some([a, b, self.subtract(c, &d)?])
            }
            Def::Perpendicular { through, to } | Def::Parallel { through, to } => {
                let [mut a, mut b, _] = self.line(to, depth + 1)?;
                if matches!(self.c.def(id), Def::Perpendicular { .. }) {
                    (a, b) = (
                        b,
                        Polynomial::constant(NEG_ONE).product(&a, &mut self.work)?,
                    );
                }
                let [x, y] = self.point(through, depth + 1)?;
                let ax = a.product(&x, &mut self.work)?;
                let by = b.product(&y, &mut self.work)?;
                let constant = self.subtract(Polynomial::constant(Rat::ZERO), &ax)?;
                Some([a, b, self.subtract(constant, &by)?])
            }
            Def::Lines(LineDef::BisectorPoints(a, b)) => self.bisector(a, b, depth + 1),
            Def::Lines(LineDef::BisectorSegment(segment)) => {
                let Def::Segment(a, b) = self.c.def(segment) else {
                    return None;
                };
                self.bisector(a, b, depth + 1)
            }
            _ if self.c.read_ids(&self.c.def(id)).is_empty() => {
                let (a, b, c) = self.c.raw_carrier(id)?;
                Some([self.constant(a)?, self.constant(b)?, self.constant(c)?])
            }
            _ => None,
        }
    }

    fn bisector(&mut self, a: Id, b: Id, depth: usize) -> Option<Line> {
        let [ax, ay] = self.point(a, depth)?;
        let [bx, by] = self.point(b, depth)?;
        let two = Polynomial::constant(Rat { num: 2, den: 1 });
        let a = self
            .subtract(bx.clone(), &ax)?
            .product(&two, &mut self.work)?;
        let b = self
            .subtract(by.clone(), &ay)?
            .product(&two, &mut self.work)?;
        let origin = [
            Polynomial::constant(Rat::ZERO),
            Polynomial::constant(Rat::ZERO),
        ];
        let lhs = self.squared_distance([ax, ay], &origin)?;
        let rhs = self.squared_distance([bx, by], &origin)?;
        Some([a, b, self.subtract(lhs, &rhs)?])
    }

    fn path(&mut self, id: Id, at: &Point, depth: usize) -> Option<Polynomial> {
        self.visit(depth)?;
        if matches!(self.c.kind(id), Kind::Line | Kind::Ray | Kind::Segment) {
            let [a, b, c] = self.line(id, depth + 1)?;
            let ax = a.product(&at[0], &mut self.work)?;
            let by = b.product(&at[1], &mut self.work)?;
            return c.add_scaled(&ax, Rat::ONE, &mut self.work)?.add_scaled(
                &by,
                Rat::ONE,
                &mut self.work,
            );
        }
        let (center, radius_squared) = self.circle(id, depth + 1)?;
        let distance = self.squared_distance(center, at)?;
        self.subtract(distance, &radius_squared)
    }

    /// The equation of the mover on its path (`PointOnPathAdapter`).
    fn driver(&mut self, path: Id, parents: &[Id]) -> Option<Polynomial> {
        let position = self.position.clone();
        if matches!(self.c.kind(path), Kind::Arc | Kind::Sector) {
            return self.part(path, &position);
        }
        if self.c.kind(path) == Kind::Conic {
            return self.equation(path, parents);
        }
        self.path(path, &position, 0)
    }

    /// The circle of a circular part: a point on it is translated like a
    /// point on its circle.
    fn part(&mut self, id: Id, at: &Point) -> Option<Polynomial> {
        let (center, start) = match self.c.def(id) {
            Def::Arc(ArcDef::Circle { center, start, .. }) => {
                (self.point(center, 0)?, self.point(start, 0)?)
            }
            Def::Arc(ArcDef::Semicircle { a, b }) => (self.midpoint(a, b, 0)?, self.point(a, 0)?),
            Def::Arc(ArcDef::Circum { a, b, c, .. }) => return self.concyclic([a, b, c], at),
            _ => return None,
        };
        let radius_squared = self.squared_distance(center.clone(), &start)?;
        let distance = self.squared_distance(center, at)?;
        self.subtract(distance, &radius_squared)
    }

    /// The determinant with rows `(x, y, x^2 + y^2)` of three points relative
    /// to a fourth one, zero when the four lie on a circle. It needs no
    /// auxiliary center, whose derivatives a contact condition would miss.
    fn concyclic(&mut self, points: [Id; 3], at: &Point) -> Option<Polynomial> {
        let mut rows = Vec::with_capacity(3);
        for id in points {
            let [x, y] = self.point(id, 0)?;
            let x = self.subtract(x, &at[0])?;
            let y = self.subtract(y, &at[1])?;
            let xx = x.product(&x, &mut self.work)?;
            let yy = y.product(&y, &mut self.work)?;
            let square = xx.add_scaled(&yy, Rat::ONE, &mut self.work)?;
            rows.push([x, y, square]);
        }
        let mut sum = Polynomial::constant(Rat::ZERO);
        for i in 0..3 {
            let [p, q] = [&rows[(i + 1) % 3], &rows[(i + 2) % 3]];
            let left = p[0].product(&q[1], &mut self.work)?;
            let right = p[1].product(&q[0], &mut self.work)?;
            let minor = self.subtract(left, &right)?;
            let term = rows[i][2].product(&minor, &mut self.work)?;
            sum = sum.add_scaled(&term, Rat::ONE, &mut self.work)?;
        }
        Some(sum)
    }

    /// The reference's numerical object (`ProverBotanasMethod.setHypotheses`):
    /// the mover's path constrains it by its own equation, unless another
    /// object than a point on it reads the path.
    fn equation(&mut self, id: Id, parents: &[Id]) -> Option<Polynomial> {
        for &reader in parents {
            if reader != id && mover_path(self.c, reader) != Some(id) {
                let inputs = self.c.read_ids(&self.c.def(reader));
                self.work.spend(inputs.len() + 1)?;
                if inputs.contains(&id) {
                    return None;
                }
            }
        }
        let [a00, a11, a22, a01, a02, a12] = self.c.conic(id)?.matrix;
        let terms = [
            (a00, 2, 0),
            (2.0 * a01, 1, 1),
            (a11, 0, 2),
            (2.0 * a02, 1, 0),
            (2.0 * a12, 0, 1),
            (a22, 0, 0),
        ];
        let at = self.position.clone();
        let mut sum = Polynomial::constant(Rat::ZERO);
        for (coefficient, x, y) in terms {
            let mut term = self.printed(coefficient)?;
            for (variable, power) in [(0, x), (1, y)] {
                for _ in 0..power {
                    term = term.product(&at[variable], &mut self.work)?;
                }
            }
            sum = sum.add_scaled(&term, Rat::ONE, &mut self.work)?;
        }
        self.large = true;
        Some(sum)
    }

    /// A coefficient as the reference's CAS reads its text
    /// (`Kernel.toGiacString` with `giacTemplateInternal`): an integer as
    /// it is, a negligible value as zero, a value Java writes without an
    /// exponent at the prover's precision, and any other as the decimal
    /// that Java writes.
    fn printed(&self, value: f64) -> Option<Polynomial> {
        if value.fract() != 0.0 && value.abs() < crate::tol::MAX_PRECISION {
            return Some(Polynomial::constant(Rat::ZERO));
        }
        if value.fract() == 0.0 || (0.01..1e8).contains(&value.abs()) {
            return self.constant(value);
        }
        // The shortest decimal that reads back as the value.
        let text = format!("{value:e}");
        let (mantissa, exponent) = text.split_once('e')?;
        let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
        let digits = mantissa.replace('.', "").parse::<i128>().ok()?;
        let exponent = exponent.parse::<i64>().ok()? - i64::try_from(decimals).ok()?;
        Some(Polynomial::constant(Rat::decimal(digits, exponent)?))
    }

    fn circle(&mut self, id: Id, depth: usize) -> Option<(Point, Polynomial)> {
        self.visit(depth)?;
        match self.c.def(id) {
            Def::CircleThrough { center, through } => {
                let a = self.point(center, depth + 1)?;
                let b = self.point(through, depth + 1)?;
                Some((a.clone(), self.squared_distance(a, &b)?))
            }
            Def::Conic(ConicDef::SegmentRadius { center, segment }) => {
                let Def::Segment(a, b) = self.c.def(segment) else {
                    return None;
                };
                let a = self.point(a, depth + 1)?;
                let b = self.point(b, depth + 1)?;
                Some((
                    self.point(center, depth + 1)?,
                    self.squared_distance(a, &b)?,
                ))
            }
            Def::CircleRadius { center, radius } => {
                let squared = match self.c.def(radius) {
                    Def::Number(_) => {
                        // Free numeric radii are eliminated as independent algebraic variables.
                        if let Some(squared) = self.radii.get(&radius) {
                            squared.clone()
                        } else {
                            let squared = self.auxiliary()?;
                            self.radii.insert(radius, squared.clone());
                            squared
                        }
                    }
                    Def::Distance(first, _) => {
                        // A point-to-point distance exposes its endpoint coordinates
                        // to the prover. The circle uses the first coordinate as radius.
                        let [x, _] = self.point(first, depth + 1)?;
                        x.product(&x, &mut self.work)?
                    }
                    _ => return None,
                };
                Some((self.point(center, depth + 1)?, squared))
            }
            _ => None,
        }
    }

    fn intersection_paths(&self, id: Id) -> Option<[Id; 2]> {
        match self.c.def(id) {
            Def::IntersectLines(first, second)
            | Def::Point(PointDef::LineIntersection { first, second }) => Some([first, second]),
            Def::IntersectLineCircle { line, circle, .. } => Some([line, circle]),
            Def::IntersectLineConic(d)
                if self.c.kind(d.line) == Kind::Line && self.c.kind(d.conic) == Kind::Circle =>
            {
                Some([d.line, d.conic])
            }

            Def::IntersectCircles { c1, c2, .. } => Some([c1, c2]),
            _ => None,
        }
    }

    fn trace(&mut self, id: Id, output: &Point, depth: usize) -> Option<()> {
        let Some([first, second]) = self.intersection_paths(id) else {
            let [x, y] = self.point(id, depth)?;
            let constraints = [self.subtract(x, &output[0])?, self.subtract(y, &output[1])?];
            self.equations.extend(constraints);
            return Some(());
        };
        let constraints = [
            self.path(first, output, depth)?,
            self.path(second, output, depth)?,
        ];
        self.equations.extend(constraints);
        self.constrain_output(id, [first, second], output, depth)
    }

    /// The further equation of an output of an intersection of a line and a
    /// circle, or of two circles (the prover's `intersection_constraint`):
    /// it differs from the other output, when that is part of the system,
    /// or else, with an index and without a labelled pair of outputs, from
    /// the point both inputs already share by construction. Both at once
    /// leave the reference without one of its equations.
    fn constrain_output(
        &mut self,
        id: Id,
        [first, second]: [Id; 2],
        output: &Point,
        depth: usize,
    ) -> Option<()> {
        let Some((pair, indexed)) = symbolic_intersection(self.c, id) else {
            return Some(());
        };
        let same = |other: [Id; 2]| other == pair || other == [pair[1], pair[0]];
        let earlier = self
            .outputs
            .iter()
            .find(|(other, _)| same(*other))
            .map(|(_, point)| point.clone());
        self.outputs.push((pair, output.clone()));
        self.work.spend(self.c.child_count(first) + 1)?;
        let labelled = self.c.children(first).any(|other| {
            symbolic_intersection(self.c, other)
                .is_some_and(|(pair, indexed)| !indexed && same(pair))
        });
        let shared = if indexed && !labelled {
            let budget = Budget::new(CHILDREN_WORK);
            self.work
                .spend(self.c.child_count(first) + self.c.child_count(second))?;
            let circles = self.c.kind(first) == Kind::Circle;
            shared_point(self.c, id, first, second, circles, &budget)?
        } else {
            None
        };
        let other = match (earlier, shared) {
            (Some(_), Some(_)) => return None,
            (Some(other), None) => other,
            (None, Some(shared)) => self.point(shared, depth)?,
            (None, None) => return Some(()),
        };
        let distance = self.squared_distance(output.clone(), &other)?;
        let nonzero = distance.product(&self.auxiliary()?, &mut self.work)?;
        let condition = self.subtract(nonzero, &Polynomial::constant(Rat::ONE))?;
        self.equations.push(condition);
        self.large = true;
        Some(())
    }

    fn exclude_coincidences(&mut self, driver: Id, parents: &[Id]) -> Option<()> {
        let (endpoints, along) = match self.c.def(driver) {
            Def::Line(a, b) | Def::Segment(a, b) | Def::Vector(VectorDef::RayPoints(a, b)) => {
                let free = |id| matches!(self.c.def(id), Def::FreePoint { .. });
                let along = if free(a) && free(b) {
                    let [ax, _] = self.point(a, 0)?;
                    let [bx, _] = self.point(b, 0)?;
                    // On the carrier, equality in a varying coordinate
                    // is equivalent to coincidence with the endpoint.
                    Some(usize::from(self.subtract(ax, &bx)?.is_zero()))
                } else {
                    None
                };
                (vec![a, b], along)
            }
            Def::CircleThrough { through, .. } => (self.joined(&[through], parents)?, None),
            // The points a circular part is drawn through (`pointsOnConic`).
            Def::Arc(ArcDef::Circle { start, .. }) => (self.joined(&[start], parents)?, None),
            Def::Arc(ArcDef::Semicircle { a, b }) => (self.joined(&[a, b], parents)?, None),
            Def::Arc(ArcDef::Circum { a, b, c, .. }) => (self.joined(&[a, b, c], parents)?, None),
            _ => return Some(()),
        };
        let mut nonzero = Polynomial::variable(SATURATION);
        let mut changed = false;
        for endpoint in endpoints {
            if self.numeric_point(endpoint) {
                let fixed = self.point(endpoint, 0)?;
                let distance = if let Some(axis) = along {
                    self.subtract(self.position[axis].clone(), &fixed[axis])?
                } else {
                    self.squared_distance(fixed, &self.position.clone())?
                };
                nonzero = nonzero.product(&distance, &mut self.work)?;
                changed = true;
            }
        }
        if changed {
            let condition = self.subtract(nonzero, &Polynomial::constant(Rat::ONE))?;
            self.equations.push(condition);
        }
        Some(())
    }

    /// The points of `through` that a line joins with the mover and that
    /// the mover is not at (`GeoPoint.isEqual`, up to the standard precision).
    fn joined(&mut self, through: &[Id], parents: &[Id]) -> Option<Vec<Id>> {
        let mover = self.mover;
        self.work.spend(parents.len() * through.len())?;
        let joined = |point: Id| {
            parents.iter().any(|&id| {
                matches!(self.c.def(id), Def::Line(a, b)
                    if [a, b] == [point, mover] || [b, a] == [point, mover])
            }) && !matches!((self.c.point(point), self.c.point(mover)), (Some(p), Some(q))
                if is_equal(p.0, q.0) && is_equal(p.1, q.1))
        };
        Some(through.iter().copied().filter(|&p| joined(p)).collect())
    }

    fn numeric_point(&self, id: Id) -> bool {
        matches!(self.c.def(id), Def::FreePoint { .. }) || mover_path(self.c, id).is_some()
    }

    fn envelope(
        &mut self,
        path: Id,
        driver_path: Id,
        parents: &[Id],
        output: &Point,
    ) -> Option<()> {
        let driver = self.driver(driver_path, parents)?;
        let family = if matches!(self.c.kind(path), Kind::Arc | Kind::Sector) {
            self.part(path, output)?
        } else {
            self.path(path, output, 0)?
        };
        // The virtual tracer only receives circle incidence constraints when
        // its current path is a circle. A single-point conic has no such rule.
        if self
            .c
            .circle(path)
            .is_some_and(|(_, _, radius)| radius == 0.0)
        {
            self.equations.push(driver);
            return Some(());
        }
        if !self.points.is_empty() {
            return None;
        }
        // With a free radius there are more variables than incidence
        // equations, so the Jacobian supplies no contact constraint.
        if !driver.is_zero() && !family.is_zero() && self.radii.is_empty() {
            // The gradients in the mover coordinates are dependent at a contact.
            let du = driver.derivative(MOVER_X, &mut self.work)?;
            let dv = driver.derivative(MOVER_Y, &mut self.work)?;
            let fu = family.derivative(MOVER_X, &mut self.work)?;
            let fv = family.derivative(MOVER_Y, &mut self.work)?;
            let lhs = du.product(&fv, &mut self.work)?;
            let rhs = dv.product(&fu, &mut self.work)?;
            let contact = self.subtract(lhs, &rhs)?;
            self.equations.push(contact);
        }
        self.equations.extend([driver, family]);
        Some(())
    }

    fn condition(&mut self, boolean: Id) -> Option<Polynomial> {
        // Two segments compared with `==` are congruent: their squared
        // lengths agree (`AlgoAreCongruent`).
        use crate::expr::{Bin, Operand};
        let (Bin::Equal, [Operand::Segment([a, b]), Operand::Segment([d, e])]) =
            crate::expr::comparison(self.c, boolean)?
        else {
            return None;
        };
        let (a, b) = (self.point(a, 0)?, self.point(b, 0)?);
        let (d, e) = (self.point(d, 0)?, self.point(e, 0)?);
        let lhs = self.squared_distance(a, &b)?;
        let rhs = self.squared_distance(d, &e)?;
        self.subtract(lhs, &rhs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHARED: &str = "O = (0, 0)\nR = (3, 0)\nk = Circle(O, R)\nP = Point(k)\nQ = (6, 0)\n\
                          j = Circle(Q, P)\nh = Line(O, P)\n";
    fn matrix(rows: &[&[f64]]) -> Vec<Vec<f64>> {
        rows.iter().map(|row| row.to_vec()).collect()
    }

    fn quartic() -> Vec<Vec<f64>> {
        matrix(&[
            &[0.0, 0.0, -9.0, 0.0, 1.0],
            &[0.0, 0.0, -24.0, 0.0, 0.0],
            &[135.0, 0.0, 2.0, 0.0, 0.0],
            &[-24.0, 0.0, 0.0, 0.0, 0.0],
            &[1.0, 0.0, 0.0, 0.0, 0.0],
        ])
    }

    fn equation(script: &str) -> Option<Vec<Vec<f64>>> {
        let c = crate::script::load(script).ok()?;
        let id = c.id("c")?;
        c.implicit_coefficients(id).map(|m| m.to_vec())
    }

    fn negated(matrix: &[Vec<f64>]) -> Vec<Vec<f64>> {
        matrix
            .iter()
            .map(|row| row.iter().map(|v| -v).collect())
            .collect()
    }

    #[test]
    fn an_indexed_intersection_excludes_the_point_shared_with_the_mover() {
        // The mover P lies on the line and the circle by construction; the
        // indexed output is the other intersection (`locusequation-classic-008`).
        for index in [1, 2] {
            let found = equation(&format!(
                "{SHARED}M = Intersect(h, j, {index})\nc = LocusEquation(M, P)"
            ))
            .unwrap();
            let expected = quartic();
            assert!(
                found == expected || found == negated(&expected),
                "{index}: {found:?}"
            );
        }
        // The other intersection of two circles sharing the mover lies on
        // the mover's circle.
        let found = equation(&format!(
            "{SHARED}M = Intersect(k, j, 2)\nc = LocusEquation(M, P)"
        ))
        .unwrap();
        assert!(found == [&[-9.0, 0.0, 1.0], &[0.0, 0.0, 0.0], &[1.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_mover_within_the_tolerance_of_a_point_of_its_part_is_at_it() {
        let at = |parameter: &str| {
            equation(&format!(
                "O = (0, 0)\nR = (3, 0)\nA = (0, 3)\nB = (-3, 0)\n\
                 s = CircumcircularArc(R, A, B)\nP = Point(s, {parameter})\n\
                 h = Line(A, P)\nn = PerpendicularLine(A, h)\nm = Line(O, P)\n\
                 M = Intersect(n, m)\nc = LocusEquation(M, P)"
            ))
        };
        let near = at("0.500000000001");
        assert!(near.is_some() && near != at("0.3"), "{near:?}");
        assert_eq!(near, at("0.499999999999"));
        assert_eq!(near, at("0.5"));
    }

    #[test]
    fn a_labelled_pair_keeps_the_shared_point() {
        // With a labelled pair of outputs the adapters add no exclusion: the
        // mover's circle is part of the locus, also for an indexed output.
        let circle = [[-9.0, 0.0, 1.0], [0.0; 3], [1.0, 0.0, 0.0]];
        let mut expected = vec![vec![0.0; 7]; 7];
        for (x, row) in quartic().iter().enumerate() {
            for (y, value) in row.iter().enumerate() {
                for (u, factors) in circle.iter().enumerate() {
                    for (v, factor) in factors.iter().enumerate() {
                        expected[x + u][y + v] += value * factor;
                    }
                }
            }
        }
        for tail in [
            "M = Intersect(h, j)\nc = LocusEquation(M_{1}, P)",
            "M = Intersect(h, j)\nN = Intersect(h, j, 1)\nc = LocusEquation(N, P)",
        ] {
            let found = equation(&format!("{SHARED}{tail}")).unwrap();
            assert!(
                found == expected || found == negated(&expected),
                "{tail}: {found:?}"
            );
        }
    }

    #[test]
    fn two_outputs_of_one_intersection_differ() {
        // `locusequation-carrier`: the midpoint of both outputs, without the
        // branch where they are the same point.
        let script = "A = (-4, 3)\nB = (4, 3)\ng = Line(A, B)\nP = Point(g)\nO = (0, 0)\n\
                      R = (3, 0)\nk = Circle(O, R)\nQ = (0, 1)\nh = Line(Q, P)\n\
                      N = Intersect(h, k, 1)\nS = Intersect(h, k, 2)\nM = Midpoint(N, S)\n\
                      c = LocusEquation(M, P)";
        let expected = matrix(&[&[0.0, -1.0, 1.0], &[0.0; 3], &[1.0, 0.0, 0.0]]);
        let found = equation(script).unwrap();
        assert!(
            found == expected || found == negated(&expected),
            "{found:?}"
        );
        // With a shared point as well the reference loses an equation.
        let script = format!(
            "{SHARED}N = Intersect(h, j, 1)\nS = Intersect(h, j, 2)\nM = Midpoint(N, S)\n\
             c = LocusEquation(M, P)"
        );
        assert!(equation(&script).is_none());
    }

    #[test]
    fn a_conic_read_by_another_object_has_no_equation() {
        let script = |statement: &str| {
            format!(
                "F = (-2, 0)\nG = (2, 0)\nT = (0, 2)\nk = Ellipse(F, G, T)\nP = Point(k)\n\
                 Q = (3, 1)\nh = Line(Q, P)\n{statement}"
            )
        };
        assert!(equation(&script("M = Midpoint(P, Q)\nc = LocusEquation(M, P)")).is_some());
        assert!(equation(&script("M = Intersect(h, k, 1)\nc = LocusEquation(M, P)")).is_none());
        // Only the path of the mover is read as an equation, and not for a
        // condition.
        assert!(equation(&script(
            "b = Distance(P, Q) == Distance(P, F)\nc = LocusEquation(b, P)"
        ))
        .is_none());
    }

    #[test]
    fn coefficients_are_read_like_the_texts_of_the_reference() {
        let c = crate::script::load("A = (0, 0)").unwrap();
        let geometry = Geometry::new(&c, c.id("A").unwrap(), coordinates(MOVER_X, MOVER_Y));
        for (value, num, den) in [
            (3.0, 3, 1),
            (1e9, 1_000_000_000, 1),
            (1.0 / 3.0, 3333, 10_000),
            (-1.00001, -1, 1),
            (0.005, 5, 1000),
            (-1.5e-7, -15, 100_000_000),
            (1e-13, 0, 1),
            (123_456_789.5, 1_234_567_895, 10),
        ] {
            assert_eq!(
                geometry.printed(value),
                Some(Polynomial::constant(Rat::new(num, den).unwrap())),
                "{value}"
            );
        }
        assert_eq!(geometry.printed(f64::NAN), None);
        assert_eq!(geometry.printed(f64::INFINITY), None);
    }

    #[test]
    fn an_unchanged_system_is_not_eliminated_again() {
        let mut c = crate::script::load(
            "F = (-2, 0)\nG = (2, 0)\nT = (0, 2)\nk = Ellipse(F, G, T)\nP = Point(k)\n\
             Q = (3, 1)\nM = Midpoint(P, Q)\nc = LocusEquation(M, P)",
        )
        .unwrap();
        let (point, mover) = (c.id("M").unwrap(), c.id("P").unwrap());
        let definition = Definition::Traced { point, mover };
        let parents = definition.parents(&c).unwrap();
        let mut last = None;
        let first = definition.coefficients(&c, &parents, &mut last);
        assert!(first.is_some());
        // A marked result comes back while the system stays the same.
        let marked = Some(vec![vec![7.0]]);
        last.as_mut().unwrap().coefficients = marked.clone();
        c.move_point(mover, 0.0, 2.0).unwrap();
        assert_eq!(definition.coefficients(&c, &parents, &mut last), marked);
        c.move_point(c.id("Q").unwrap(), 4.0, 1.0).unwrap();
        assert_ne!(definition.coefficients(&c, &parents, &mut last), marked);
    }
}
