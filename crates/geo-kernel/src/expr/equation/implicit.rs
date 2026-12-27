// Licensed under the EUPL 1.2.

use super::{build_normal, Builder, Entry, NotPolynomial, Poly};
use crate::algo::implicit::quadtree::{self, Polynomial, Window};
use crate::algo::implicit::{barycentric, locus_equation};
use crate::algo::{conic_nd::ConicData, general_conic};
use crate::expr::{eval, parse, shift_children, Bin, Elem, Element, Lit, Node, Raw, Slot, Ty};
use crate::kernel::locus::{LocusPoint, HEADLESS_VIEW};
use crate::{Construction, Def, Error, Id, Kind, Value};

mod residual;
pub(super) use residual::supports_residual;
mod transform;
pub(crate) use transform::{exec as exec_transform, inversion_equation, invert, is_image};

/// Coefficients indexed by the power of x, then by the power of y.
pub type Coefficients = Vec<Vec<f64>>;

pub(crate) const MAX_DEGREE: u32 = 32;

#[derive(Debug)]
pub(crate) struct Record {
    source: Source,
    // Equation.preferredDegree is set by the XML expression type.
    pub(crate) preferred_kind: Option<Kind>,
    /// setExpanded retains the evaluated residual when an exponent
    /// becomes integral again. The next XML load builds a fresh curve.
    pub(crate) expanded_residual: bool,
    pub(crate) kind: Kind,
    pub(crate) coefficients: Coefficients,
    pub(crate) conic: Option<ConicData>,
    /// `coeffSquarefree`: the factors the curve is traced by; empty when the
    /// whole polynomial is the one factor.
    pub(crate) factors: Vec<Coefficients>,
    fingerprint: u64,
    /// The last paths (`GeoImplicitCurve.getLocus`), with the fingerprint and
    /// the window each was traced for: the construction's and a view's.
    trace: std::sync::Mutex<Vec<Trace>>,
    construction_parents: Option<Box<[Id]>>,
    locus_inputs: Option<Vec<[u64; 3]>>,
    solved: Option<Box<locus_equation::Solved>>,
    #[cfg(feature = "giac")]
    giac_equation: Option<String>,
}

#[derive(Debug)]
struct Trace {
    key: (u64, [u64; 6]),
    points: std::sync::Arc<[LocusPoint]>,
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Equation([u32; 2]),
    Residual([u32; 2]),
    /// A variable-degree equation at a non-polynomial exponent. Retry the
    /// coefficient builder whenever its inputs change.
    DynamicResidual([u32; 2]),
    Matrix,
    #[cfg(feature = "giac")]
    Giac {
        source: Id,
        op: crate::expr::cas::Op,
    },
    Function(Id),
    Points(Id),
    Cubic([Id; 4]),
    LocusEquation(locus_equation::Definition),
    Triangle {
        vertices: [Id; 3],
        sides: [u32; 2],
    },
    /// The image of another implicit curve ([`transform`]).
    Transform {
        source: Id,
        map: transform::ImplicitMap,
    },
}

impl Source {
    fn residual(self) -> Option<[u32; 2]> {
        match self {
            Self::Residual(sides) | Self::DynamicResidual(sides) => Some(sides),
            _ => None,
        }
    }
}

impl Record {
    pub(crate) fn accepts_equation_type(&self) -> bool {
        matches!(
            self.source,
            Source::Equation(_) | Source::DynamicResidual(_)
        )
    }

    fn new(source: Source) -> Self {
        Self {
            source,
            preferred_kind: None,
            expanded_residual: false,
            kind: Kind::ImplicitCurve,
            coefficients: Vec::new(),
            conic: None,
            factors: Vec::new(),
            fingerprint: 0,
            trace: std::sync::Mutex::new(Vec::new()),
            construction_parents: None,
            locus_inputs: None,
            solved: None,
            #[cfg(feature = "giac")]
            giac_equation: None,
        }
    }

    fn update_residual(&mut self) -> Value {
        // Views retain recent drawings by label across reconstruction.
        // A per-record counter would alias a new curve with the same label.
        // This process-local cache token is never serialized.
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.fingerprint = NEXT.fetch_add(1, Ordering::Relaxed);
        self.kind = Kind::ImplicitCurve;
        self.coefficients.clear();
        self.factors.clear();
        self.conic = None;
        Value::ImplicitCurve
    }

    pub(super) fn sides(&self) -> Option<[u32; 2]> {
        match self.source {
            Source::Equation(sides) | Source::Residual(sides) | Source::DynamicResidual(sides) => {
                Some(sides)
            }
            _ => None,
        }
    }
}

pub(super) fn definition(
    c: &mut Construction,
    label: &str,
    sides: [parse::Parsed; 2],
) -> Result<Id, Error> {
    add_equation(c, label, sides, Source::Equation)
}

pub(super) fn residual_definition(
    c: &mut Construction,
    label: &str,
    sides: [parse::Parsed; 2],
) -> Result<Id, Error> {
    add_equation(c, label, sides, Source::Residual)
}

fn add_equation(
    c: &mut Construction,
    label: &str,
    sides: [parse::Parsed; 2],
    source: fn([u32; 2]) -> Source,
) -> Result<Id, Error> {
    let first = c.exprs.entries.len();
    let sides = store_sides(c, sides);
    let result = add(c, label, Record::new(source(sides)));
    if let Ok(id) = result {
        c.set_equation_form(id, crate::kernel::EquationForm::User)?;
    } else {
        c.exprs.entries.truncate(first);
    }
    result
}

fn store_sides(c: &mut Construction, sides: [parse::Parsed; 2]) -> [u32; 2] {
    sides.map(|parsed| {
        let index = c.exprs.entries.len() as u32;
        c.exprs.entries.push(Entry::new(c, parsed, true));
        index
    })
}

/// GeoConic.getEquation reparses the element's value string.
pub(in crate::expr) fn selected_conic(c: &Construction, slot: &Slot) -> Option<ConicData> {
    let text = crate::expr::commands::text::conic_index_equation(c, slot)?;
    let (left, right) = super::split_equation(&text).ok()?;
    let left = Entry::new(c, parse::parse_equation_left(c, left).ok()?, true);
    let right = Entry::new(c, parse::parse_equation(c, right).ok()?, true);
    let (degree, coefficients) = normal(c, &left, Some(&right), None).ok()?;
    if degree != 2 {
        return None;
    }
    let at = |x, y| {
        coefficients
            .get(x)
            .and_then(|row: &Vec<f64>| row.get(y))
            .copied()
            .unwrap_or(0.0)
    };
    let mut conic = ConicData::new();
    super::set_conic(
        &mut conic,
        &[at(2, 0), at(1, 1), at(0, 2), at(1, 0), at(0, 1), at(0, 0)],
    );
    Some(conic)
}

impl Construction {
    /// Adds a saved implicit polynomial with all coefficients given explicitly.
    /// An empty matrix represents an undefined saved curve.
    pub fn add_implicit_coefficients(
        &mut self,
        label: &str,
        coefficients: Coefficients,
    ) -> Result<Id, Error> {
        let size = MAX_DEGREE as usize + 1;
        if coefficients.len() > size
            || coefficients.iter().any(|row| row.len() > size)
            || coefficients.iter().flatten().any(|n| !n.is_finite())
        {
            return Err(Error::UnknownObject);
        }
        let id = add(
            self,
            label,
            Record {
                fingerprint: fingerprint(&coefficients, &[]),
                coefficients,
                ..Record::new(Source::Matrix)
            },
        )?;
        self.set_equation_form(id, crate::kernel::EquationForm::Implicit)?;
        Ok(id)
    }

    /// The current implicit polynomial, indexed by the powers of x and y.
    pub fn implicit_coefficients(&self, id: Id) -> Option<&[Vec<f64>]> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.implicit_coefficients(output);
        }
        let Def::ImplicitCurve(index) = self.def(id) else {
            return None;
        };
        let record = &self.implicit_curves[index as usize].1;
        (record.kind == Kind::ImplicitCurve
            && record.source.residual().is_none()
            && self.value(id).is_defined())
        .then_some(&record.coefficients)
    }

    /// Whether the object is the equation of a `LocusEquation` or an
    /// `Envelope` command, whose overall sign carries no meaning.
    pub fn is_locus_equation(&self, id: Id) -> bool {
        matches!(self.def(id), Def::ImplicitCurve(index)
            if matches!(self.implicit_curves[index as usize].1.source, Source::LocusEquation(_)))
    }

    /// A cache key for the current implicit surface. The low bit separates
    /// expression revisions from coefficient hashes in caches shared by views.
    pub fn implicit_revision(&self, id: Id) -> Option<u64> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.implicit_revision(output);
        }
        let Def::ImplicitCurve(index) = self.def(id) else {
            return None;
        };
        let record = &self.implicit_curves[index as usize].1;
        Some((record.fingerprint << 1) | u64::from(record.source.residual().is_some()))
    }

    /// The degree of the current polynomial after evaluating its coefficients.
    pub fn implicit_degree(&self, id: Id) -> Option<usize> {
        Some(
            self.implicit_coefficients(id)?
                .iter()
                .enumerate()
                .flat_map(|(x, row)| {
                    row.iter().enumerate().filter_map(move |(y, &v)| {
                        (v.abs() > crate::tol::STANDARD_PRECISION).then_some(x + y)
                    })
                })
                .max()
                .unwrap_or(0),
        )
    }
}

impl Construction {
    /// The surface used by both tracing and path-point refinement.
    pub(crate) fn implicit_surface(&self, id: Id) -> Option<residual::CurveSurface<'_>> {
        if !self.value(id).is_defined() {
            return None;
        }
        let Def::ImplicitCurve(index) = self.def(id) else {
            return None;
        };
        let record = &self.implicit_curves[index as usize].1;
        if let Some(sides) = record.source.residual() {
            return Some(residual::CurveSurface::expression(self, sides));
        }
        let full = self.implicit_coefficients(id)?;
        let factors = if record.factors.is_empty() {
            vec![full]
        } else {
            record.factors.iter().map(Vec::as_slice).collect()
        };
        Some(residual::CurveSurface::Polynomial(Polynomial {
            full,
            factors,
        }))
    }

    /// The path of an implicit curve (`GeoImplicitCurve.getLocus`) in the
    /// window of the views that show it; empty when the trace runs out of
    /// work.
    pub(crate) fn implicit_path(&self, id: Id) -> Option<(std::sync::Arc<[LocusPoint]>, Window)> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.implicit_path(output);
        }
        let view = self.implicit_view(id);
        Some((self.implicit_locus(id, view)?, Window::new(view)))
    }

    /// The locus of the implicit curve `id` (`GeoImplicitCurve.getLocus`)
    /// traced in the window `view` (`[xmin, xmax, ymin, ymax, xscale,
    /// yscale]`, the scales in pixels per unit): the pieces of the curve,
    /// each starting at a point whose `line_to` is false. When the trace runs
    /// out of work a polynomial curve is empty, an expression curve keeps the
    /// points found so far.
    pub fn implicit_locus(&self, id: Id, view: [f64; 6]) -> Option<std::sync::Arc<[LocusPoint]>> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.implicit_locus(output, view);
        }
        let surface = self.implicit_surface(id)?;
        let Def::ImplicitCurve(index) = self.def(id) else {
            return None;
        };
        let record = &self.implicit_curves[index as usize].1;
        let key = (self.implicit_revision(id)?, view.map(f64::to_bits));
        let mut traces = record.trace.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = traces.iter().find(|t| t.key == key) {
            return Some(t.points.clone());
        }
        let mut points = quadtree::trace(&surface, Window::new(view)).unwrap_or_default();
        if let residual::CurveSurface::Polynomial(poly) = &surface {
            quadtree::add_single_points(&poly.factors, &mut points);
        } else if surface.exhausted() {
            // An enclosing work allowance can be shorter than a full trace.
            // Never cache a partial result for subsequent frames.
            return None;
        }
        let points: std::sync::Arc<[LocusPoint]> = points.into();
        // the construction's window and one view's
        if traces.len() == 2 {
            traces.remove(0);
        }
        traces.push(Trace {
            key,
            points: points.clone(),
        });
        Some(points)
    }

    /// `Kernel.getViewBoundsForGeo`: the bounds of the views that show the
    /// object, or those `doUpdatePath` takes when no view does.
    fn implicit_view(&self, id: Id) -> [f64; 6] {
        let (shown, second) = self.locus_views(id).unwrap_or(([true, false], None));
        let mut bounds = [
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let views = [
            shown[0].then(|| self.first_locus_view().unwrap_or(HEADLESS_VIEW)),
            second.filter(|_| shown[1]),
        ];
        for v in views.into_iter().flatten() {
            bounds = [
                bounds[0].min(v[0]),
                bounds[1].max(v[1]),
                bounds[2].min(v[2]),
                bounds[3].max(v[3]),
                bounds[4].max(v[4]),
                bounds[5].max(v[5]),
            ];
        }
        if bounds[0] == f64::INFINITY {
            [-10.0, 10.0, -10.0, 10.0, 10.0, 10.0]
        } else {
            bounds
        }
    }
}

fn add(c: &mut Construction, label: &str, record: Record) -> Result<Id, Error> {
    let index = c.implicit_curves.len() as u32;
    c.implicit_curves.push((c.len(), record));
    let result = c.add(label, Def::ImplicitCurve(index));
    if result.is_err() {
        c.implicit_curves.pop();
    }
    result
}

#[cfg(feature = "giac")]
pub(crate) fn add_giac_rewrite(
    c: &mut Construction,
    label: &str,
    source: Id,
    op: crate::expr::cas::Op,
) -> Result<Id, Error> {
    use crate::expr::cas::Op;
    use crate::kernel::EquationForm;
    let id = add(c, label, Record::new(Source::Giac { source, op }))?;
    let form = if matches!(op, Op::Factor | Op::IFactor) {
        EquationForm::User
    } else {
        EquationForm::Implicit
    };
    c.set_equation_form(id, form)?;
    Ok(id)
}

#[cfg(feature = "giac")]
pub(crate) fn giac_equation(c: &Construction, id: Id) -> Option<&str> {
    let Def::ImplicitCurve(index) = c.def(id) else {
        return None;
    };
    c.implicit_curves[index as usize].1.giac_equation.as_deref()
}

pub(crate) fn parents(c: &Construction, index: u32) -> Vec<Id> {
    let mut parents = Vec::new();
    let record = &c.implicit_curves[index as usize].1;
    match record.source {
        Source::Equation(sides)
        | Source::Residual(sides)
        | Source::DynamicResidual(sides)
        | Source::Triangle { sides, .. } => {
            if let Source::Triangle { vertices, .. } = c.implicit_curves[index as usize].1.source {
                parents.extend(vertices);
            }
            for entry in sides {
                parents.extend(&c.exprs.entries[entry as usize].parents);
            }
        }
        Source::Function(id) | Source::Points(id) => parents.push(id),
        #[cfg(feature = "giac")]
        Source::Giac { source, .. } => parents.push(source),
        Source::Cubic(inputs) => parents.extend(inputs),
        Source::Transform { source, map } => {
            parents.push(source);
            map.parents(&mut parents);
        }
        Source::LocusEquation(_) => {
            return record
                .construction_parents
                .as_deref()
                .unwrap_or_default()
                .to_vec();
        }
        Source::Matrix => {}
    }
    parents.sort_unstable();
    parents.dedup();
    parents
}

fn normal(
    c: &Construction,
    lhs: &Entry,
    rhs: Option<&Entry>,
    affine: Option<[[f64; 3]; 3]>,
) -> Result<(u32, Coefficients), NotPolynomial> {
    let mut builder = if affine.is_some() {
        Builder::empty()
    } else {
        Builder::function(lhs)
    };
    builder.max_degree = MAX_DEGREE;
    let poly = if let (Some(affine), Some(rhs)) = (affine, rhs) {
        let [left, right] = substitute_affine(&mut builder, [lhs, rhs], affine)?;
        build_normal(c, &mut builder, left, right)?
    } else if let Some(rhs) = rhs {
        let offset = builder.nodes.len() as u32;
        builder.nodes.extend(rhs.nodes.iter().map(|node| {
            let mut node = *node;
            shift_children(&mut node, offset);
            node
        }));
        builder.lits.extend(rhs.lits.iter().cloned());
        build_normal(c, &mut builder, lhs.root, offset + rhs.root)?
    } else {
        let root = match builder.node(lhs.root) {
            Node::SystemFunction(2, body) => {
                for node in &mut builder.nodes {
                    match *node {
                        Node::Local(0, _) => *node = Node::Var,
                        Node::Local(1, _) => *node = Node::VarY,
                        _ => {}
                    }
                }
                body
            }
            Node::SystemFunction(..) => return Err(NotPolynomial::ImplicitCurve),
            _ => lhs.root,
        };
        builder.expand(c, root)?
    };
    matrix(c, &mut builder, poly)
}

fn cubic_matrix(c: &Construction, cubic: barycentric::Cubic) -> Option<Coefficients> {
    let mut builder = Builder::empty();
    builder.max_degree = 3;
    let x = builder.push(Node::Var);
    let y = builder.push(Node::VarY);
    let zero = builder.push(Node::Num(0.0));
    let two = builder.push(Node::Num(2.0));
    let three = builder.push(Node::Num(3.0));
    let coordinates = cubic.coordinates.map(|[constant, dx, dy]| {
        let dx = builder.push(Node::Num(dx));
        let dy = builder.push(Node::Num(dy));
        let constant = builder.push(Node::Num(constant));
        let y = builder.push(Node::Bin(Bin::Mul, dy, y));
        let x = builder.push(Node::Bin(Bin::Mul, dx, x));
        let linear = builder.push(Node::Bin(Bin::Add, y, x));
        builder.push(Node::Bin(Bin::Add, linear, constant))
    });
    let squares = coordinates.map(|coordinate| builder.push(Node::Bin(Bin::Pow, coordinate, two)));
    let monomial = |builder: &mut Builder, coefficient, factors: &[u32]| {
        let coefficient = builder.push(Node::Num(coefficient));
        factors.iter().fold(coefficient, |product, &factor| {
            builder.push(Node::Bin(Bin::Mul, product, factor))
        })
    };
    let mut sum = zero;
    for (p, [vertex, mixed, swapped]) in cubic.cyclic.into_iter().enumerate() {
        let q = (p + 1) % 3;
        let cube = builder.push(Node::Bin(Bin::Pow, coordinates[p], three));
        for term in [
            monomial(&mut builder, vertex, &[cube]),
            monomial(&mut builder, mixed, &[squares[p], coordinates[q]]),
            monomial(&mut builder, swapped, &[squares[q], coordinates[p]]),
        ] {
            sum = builder.push(Node::Bin(Bin::Add, sum, term));
        }
        if p == 0 {
            let term = monomial(&mut builder, cubic.central, &coordinates);
            sum = builder.push(Node::Bin(Bin::Add, sum, term));
        }
    }
    let polynomial = build_normal(c, &mut builder, zero, sum).ok()?;
    let (_, coefficients) = matrix(c, &mut builder, polynomial).ok()?;
    coefficients
        .iter()
        .flatten()
        .all(|n| n.is_finite())
        .then_some(coefficients)
}

fn matrix(
    c: &Construction,
    builder: &mut Builder,
    poly: Poly,
) -> Result<(u32, Coefficients), NotPolynomial> {
    let degree = poly.degree();
    if degree > MAX_DEGREE {
        return Err(NotPolynomial::ImplicitCurve);
    }
    let (nx, ny) = poly
        .0
        .iter()
        .fold((0, 0), |(x, y), term| (x.max(term.x), y.max(term.y)));
    let mut coefficients = vec![vec![0.0; ny as usize + 1]; nx as usize + 1];
    let mut roots = vec![None; (nx as usize + 1) * (ny as usize + 1)];
    for term in poly.0 {
        let slot = &mut roots[(term.x * (ny + 1) + term.y) as usize];
        *slot = Some(slot.map_or(term.coeff, |root| builder.add(root, term.coeff)));
    }
    let mut values = builder
        .number_values(c, roots.iter().flatten().copied())
        .into_iter();
    for (root, slot) in roots.into_iter().zip(coefficients.iter_mut().flatten()) {
        if let Some(root) = root {
            *slot = values
                .next()
                .flatten()
                .or_else(|| coefficient_value(c, builder, root))
                .unwrap_or(f64::NAN);
        }
    }
    Ok((degree, coefficients))
}

fn substitute_affine(
    builder: &mut Builder,
    sides: [&Entry; 2],
    affine: [[f64; 3]; 3],
) -> Result<[u32; 2], NotPolynomial> {
    const MAX_INPUT_NODES: usize = 512;
    const WORK_LIMIT: u64 = 250_000;
    if sides.iter().map(|entry| entry.nodes.len()).sum::<usize>() > MAX_INPUT_NODES {
        return Err(NotPolynomial::ImplicitCurve);
    }
    builder.limit_expansion(WORK_LIMIT);
    builder.coefficient_locals = Some(std::array::from_fn(|i| affine[i / 3][i % 3]));
    let x = builder.push(Node::Var);
    let y = builder.push(Node::VarY);
    let substitutions: [Node; 3] = std::array::from_fn(|i| {
        let slot = |j: u32| Node::Local(u32::MAX - 3 * i as u32 - j, Elem::Num);
        let constant = builder.push(slot(0));
        let a = builder.push(slot(1));
        let b = builder.push(slot(2));
        let ax = builder.push(Node::Bin(Bin::Mul, a, x));
        let by = builder.push(Node::Bin(Bin::Mul, b, y));
        let sum = builder.push(Node::Bin(Bin::Add, ax, by));
        Node::Bin(Bin::Add, sum, constant)
    });
    let mut roots = [0; 2];
    for (entry, root) in sides.into_iter().zip(&mut roots) {
        let Node::SystemFunction(3, body) = entry.nodes[entry.root as usize] else {
            return Err(NotPolynomial::ImplicitCurve);
        };
        let offset = builder.nodes.len() as u32;
        builder
            .nodes
            .extend(entry.nodes[..entry.root as usize].iter().map(|&node| {
                if let Node::Local(index @ 0..=2, _) = node {
                    return substitutions[index as usize];
                }
                let mut node = node;
                shift_children(&mut node, offset);
                node
            }));
        builder
            .lits
            .extend_from_slice(&entry.lits[..entry.root as usize]);
        *root = offset + body;
    }
    Ok(roots)
}

fn coefficient_value(c: &Construction, builder: &Builder, root: u32) -> Option<f64> {
    let resolved;
    let nodes = if builder.coefficient_locals.is_some() {
        resolved = builder
            .nodes
            .iter()
            .map(|&node| match node {
                Node::Local(index, _) => builder.coefficient_local(index).map_or(node, Node::Num),
                _ => node,
            })
            .collect::<Vec<_>>();
        &resolved
    } else {
        &builder.nodes
    };
    let parsed = crate::expr::reparse(c, Kind::Number, nodes, &builder.lits, root)?;
    match eval::root(c, &Entry::new(c, parsed, false), None).0 {
        Raw::Num(value) => Some(value),
        _ => None,
    }
}

pub(crate) fn update(c: &mut Construction, index: u32) -> Value {
    let (owner, record) = &c.implicit_curves[index as usize];
    let owner = Id(*owner);
    let mut factors_of_update = Vec::new();
    let (kind, coefficients) = match record.source {
        Source::Matrix => {
            return if record.coefficients.is_empty() {
                Value::Undefined
            } else {
                Value::ImplicitCurve
            };
        }
        #[cfg(feature = "giac")]
        Source::Giac { source, op } => {
            if !c.value(source).is_defined() {
                return Value::Undefined;
            }
            let Some((coefficients, equation)) = crate::expr::cas::rewrite_implicit(c, source, op)
            else {
                return Value::Undefined;
            };
            c.implicit_curves[index as usize].1.giac_equation = Some(equation);
            (Kind::ImplicitCurve, coefficients)
        }
        Source::Residual(_) => {
            let record = &mut c.implicit_curves[index as usize].1;
            return record.update_residual();
        }
        Source::Equation(sides) | Source::DynamicResidual(sides) => {
            let [lhs, rhs] = sides.map(|side| &c.exprs.entries[side as usize]);
            let (degree, coefficients) = match normal(c, lhs, Some(rhs), None) {
                Ok(normal) => normal,
                Err(NotPolynomial::Residual)
                    if [lhs, rhs]
                        .iter()
                        .all(|e| residual::supports_side(e.depth, &e.nodes)) =>
                {
                    if record.kind != Kind::ImplicitCurve {
                        if c.children(owner).next().is_some() {
                            return Value::Undefined;
                        }
                        if c.exists(owner) {
                            c.set_equation_form(owner, crate::kernel::EquationForm::Implicit)
                                .ok();
                        }
                    }
                    let record = &mut c.implicit_curves[index as usize].1;
                    record.expanded_residual = record.kind == Kind::ImplicitCurve;
                    record.source = Source::DynamicResidual(sides);
                    return record.update_residual();
                }
                Err(_) => return Value::Undefined,
            };
            let [left, right] = sides;
            let kind = record.preferred_kind.unwrap_or(match degree {
                1 => Kind::Line,
                2 => Kind::Conic,
                _ => Kind::ImplicitCurve,
            });
            let factored = (kind == Kind::ImplicitCurve)
                .then(|| {
                    factored(
                        c,
                        &c.exprs.entries[left as usize],
                        &c.exprs.entries[right as usize],
                    )
                })
                .flatten();
            if let Some((factors, product)) = factored {
                factors_of_update = factors;
                (kind, product)
            } else {
                (kind, coefficients)
            }
        }
        Source::Function(id) => {
            let Def::Expr(def) = c.def(id) else {
                return Value::Undefined;
            };
            let Ok((_, coefficients)) = normal(c, crate::expr::entry(c, def), None, None) else {
                return Value::Undefined;
            };
            (Kind::ImplicitCurve, coefficients)
        }
        Source::Transform { source, map } => {
            let Some(coefficients) = transform::coefficients(c, source, map) else {
                return Value::Undefined;
            };
            (Kind::ImplicitCurve, coefficients)
        }
        Source::Points(id) => {
            let Some(coefficients) = through_points(c, id) else {
                return Value::Undefined;
            };
            (Kind::ImplicitCurve, coefficients)
        }
        Source::Cubic(inputs) => {
            let cubic = match barycentric::cubic(c, inputs) {
                Ok(cubic) => cubic,
                // An invalid catalogue expression aborts the update before a
                // replacement curve is installed.
                Err(barycentric::CubicError::InvalidCatalogue) if c.exists(owner) => {
                    return c.value(owner);
                }
                Err(_) => return Value::Undefined,
            };
            let Some(coefficients) = cubic_matrix(c, cubic) else {
                return Value::Undefined;
            };
            (Kind::ImplicitCurve, coefficients)
        }
        Source::LocusEquation(definition) => {
            let Some(parents) = record.construction_parents.as_deref() else {
                return Value::Undefined;
            };
            let inputs = definition.input_key(c, parents);
            if inputs.is_some() && inputs == record.locus_inputs {
                return Value::ImplicitCurve;
            }
            let mut solved = c.implicit_curves[index as usize].1.solved.take();
            let parents = c.implicit_curves[index as usize]
                .1
                .construction_parents
                .as_deref()
                .unwrap_or_default();
            let coefficients = definition.coefficients(c, parents, &mut solved);
            c.implicit_curves[index as usize].1.solved = solved;
            c.implicit_curves[index as usize].1.locus_inputs =
                if coefficients.is_some() { inputs } else { None };
            let Some(coefficients) = coefficients else {
                return Value::Undefined;
            };
            (Kind::ImplicitCurve, coefficients)
        }
        Source::Triangle {
            vertices: [a, b, d],
            sides: [left, right],
        } => {
            let (Some(a), Some(b), Some(d)) = (c.point(a), c.point(b), c.point(d)) else {
                return Value::Undefined;
            };
            let Some(affine) = barycentric::coordinates([a, b, d]) else {
                return Value::Undefined;
            };
            let Ok((_, coefficients)) = normal(
                c,
                &c.exprs.entries[left as usize],
                Some(&c.exprs.entries[right as usize]),
                Some(affine),
            ) else {
                return Value::Undefined;
            };
            (Kind::ImplicitCurve, coefficients)
        }
    };
    let replacing = c.implicit_curves[index as usize].1.kind != kind;
    if replacing && c.children(owner).next().is_some() {
        return Value::Undefined;
    }
    if replacing && c.exists(owner) {
        c.set_equation_form(owner, crate::kernel::EquationForm::Implicit)
            .ok();
    }
    let record = &mut c.implicit_curves[index as usize].1;
    if let Source::DynamicResidual(sides) = record.source {
        record.source = Source::Equation(sides);
    }
    record.kind = kind;
    record.fingerprint = fingerprint(&coefficients, &factors_of_update);
    record.coefficients = coefficients;
    record.factors = factors_of_update;
    let coefficient = |x: usize, y: usize| {
        record
            .coefficients
            .get(x)
            .and_then(|row| row.get(y))
            .copied()
            .unwrap_or(0.0)
    };
    if record.coefficients.iter().flatten().any(|n| !n.is_finite()) {
        return Value::Undefined;
    }
    match kind {
        Kind::Line => super::line_value(&[coefficient(1, 0), coefficient(0, 1), coefficient(0, 0)]),
        Kind::Conic => {
            let mut data = record.conic.unwrap_or_default();
            super::set_conic(
                &mut data,
                &[
                    coefficient(2, 0),
                    coefficient(1, 1),
                    coefficient(0, 2),
                    coefficient(1, 0),
                    coefficient(0, 1),
                    coefficient(0, 0),
                ],
            );
            let value = general_conic::value(kind, &data);
            record.conic = Some(data);
            value
        }
        _ => Value::ImplicitCurve,
    }
}

fn fingerprint(coefficients: &[Vec<f64>], factors: &[Coefficients]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for matrix in std::iter::once(coefficients).chain(factors.iter().map(Vec::as_slice)) {
        matrix.len().hash(&mut hash);
        for row in matrix {
            row.len().hash(&mut hash);
            for value in row {
                value.to_bits().hash(&mut hash);
            }
        }
    }
    hash.finish()
}

/// `GeoImplicitCurve.fromEquation` when the right side is a constant 0: the
/// factors of the left side (`ExpressionNode.getFactorsWithoutPow`) with
/// their coefficients, and the coefficients of their product, which stand
/// for the curve (`updateFromFactors`).
fn factored(
    c: &Construction,
    lhs: &Entry,
    rhs: &Entry,
) -> Option<(Vec<Coefficients>, Coefficients)> {
    if rhs
        .nodes
        .iter()
        .any(|n| matches!(n, Node::Var | Node::VarY))
    {
        return None;
    }
    let value = eval::sample_subtree(c, rhs, rhs.root, f64::NAN);
    // `DoubleUtil.isEqual(value, 0)`
    if !(value == 0.0 || value.abs() < crate::tol::STANDARD_PRECISION) {
        return None;
    }
    let mut builder = Builder::function(lhs);
    builder.max_degree = MAX_DEGREE;
    fn collect(b: &Builder, i: u32, out: &mut Vec<u32>) {
        match b.node(i) {
            Node::Bin(Bin::Mul, left, right) => {
                collect(b, left, out);
                collect(b, right, out);
            }
            _ => out.push(i),
        }
    }
    let mut roots = Vec::new();
    collect(&builder, lhs.root, &mut roots);
    for root in &mut roots {
        if let Node::Bin(Bin::Pow, base, exponent) = builder.node(*root) {
            if matches!(builder.node(exponent), Node::Num(_)) {
                *root = base;
            }
        }
    }
    let mut factors = Vec::with_capacity(roots.len());
    for &root in &roots {
        let poly = builder.expand(c, root).ok()?;
        factors.push(matrix(c, &mut builder, poly).ok()?.1);
    }
    let product = roots[1..].iter().fold(roots[0], |product, &factor| {
        builder.push(Node::Bin(Bin::Mul, product, factor))
    });
    let poly = builder.expand(c, product).ok()?;
    let (_, product) = matrix(c, &mut builder, poly).ok()?;
    Some((factors, product))
}

pub(crate) fn raw_equation(coefficients: &[Vec<f64>], number: impl Fn(f64) -> String) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for (x, row) in coefficients.iter().enumerate().rev() {
        for (y, &coefficient) in row.iter().enumerate().rev() {
            if (x == 0 && y == 0) || coefficient == 0.0 {
                continue;
            }
            let magnitude = number(coefficient.abs());
            if magnitude == "0" {
                continue;
            }
            if out.is_empty() {
                if coefficient < 0.0 {
                    out.push('-');
                }
            } else {
                out.push_str(if coefficient < 0.0 { " - " } else { " + " });
            }
            if magnitude != "1" {
                out.push_str(&magnitude);
            }
            if x != 0 {
                out.push('x');
                if x > 1 {
                    let _ = write!(out, "^{x}");
                }
            }
            if y != 0 {
                if x != 0 {
                    out.push(' ');
                }
                out.push('y');
                if y > 1 {
                    let _ = write!(out, "^{y}");
                }
            }
        }
    }
    if out.is_empty() {
        out.push('0');
    }
    let constant = coefficients
        .first()
        .and_then(|row| row.first())
        .copied()
        .unwrap_or(0.0);
    let _ = write!(
        out,
        " = {}",
        number(if constant == 0.0 { 0.0 } else { -constant })
    );
    out
}

const MAX_INTERPOLATION_DEGREE: usize = 8;
const MAX_POINTS: usize = point_count(MAX_INTERPOLATION_DEGREE);

const fn point_count(degree: usize) -> usize {
    (degree + 1) * (degree + 2) / 2 - 1
}

fn interpolation_degree(points: usize) -> Option<usize> {
    (1..=MAX_INTERPOLATION_DEGREE).find(|&degree| point_count(degree) == points)
}

pub(crate) fn command(
    c: &mut Construction,
    label: &str,
    input: &str,
) -> Option<Result<Id, String>> {
    let (
        command @ ("ImplicitCurve" | "Cubic" | "TriangleCurve" | "LocusEquation" | "Envelope"),
        args,
    ) = crate::script::split_call(input)?
    else {
        return None;
    };
    let start = c.checkpoint();
    let result = (|| {
        let source = if command == "LocusEquation" {
            Source::LocusEquation(locus_equation::Definition::parse(c, &args)?)
        } else if command == "Envelope" {
            Source::LocusEquation(locus_equation::Definition::parse_envelope(c, &args)?)
        } else if command == "Cubic" {
            let [a, b, d, n] = args.as_slice() else {
                return Err("Cubic needs three points and a number".into());
            };
            Source::Cubic([
                barycentric::argument(c, a, Kind::Point)?,
                barycentric::argument(c, b, Kind::Point)?,
                barycentric::argument(c, d, Kind::Point)?,
                barycentric::argument(c, n, Kind::Number)?,
            ])
        } else if command == "TriangleCurve" {
            let [a, b, d, equation] = args.as_slice() else {
                return Err("TriangleCurve needs three points and an equation".into());
            };
            let vertices = [
                barycentric::argument(c, a, Kind::Point)?,
                barycentric::argument(c, b, Kind::Point)?,
                barycentric::argument(c, d, Kind::Point)?,
            ];
            let (left, right) = super::split_equation(equation)?;
            let variables = &["A", "B", "C"];
            let sides = store_sides(
                c,
                [
                    parse::parse_scoped_equation(c, left, variables)?,
                    parse::parse_scoped_equation(c, right, variables)?,
                ],
            );
            Source::Triangle { vertices, sides }
        } else if let [argument] = args.as_slice() {
            let hidden = format!("\0implicit{}", c.len());
            match c.id(argument) {
                Some(id) if c.kind(id) == Kind::List => Source::Points(id),
                Some(id) if c.kind(id) == Kind::FunctionNVar => Source::Function(id),
                Some(_) => {
                    return Err(
                        "ImplicitCurve needs a point list or a function of two variables".into(),
                    )
                }
                None if crate::expr::argument_object(c, argument, &hidden, Kind::List) => {
                    Source::Points(c.id(&hidden).expect("resolved list"))
                }
                None => {
                    let parsed = parse::parse_equation(c, argument)?;
                    if !parsed.uses_var
                        || !parsed.uses_y
                        || !matches!(parsed.tys[parsed.root as usize], Ty::Num(_))
                    {
                        return Err(
                            "ImplicitCurve needs a point list or a function of two variables"
                                .into(),
                        );
                    }
                    Source::Function(crate::expr::add(c, &hidden, parsed, Kind::FunctionNVar)?)
                }
            }
        } else {
            if interpolation_degree(args.len()).is_none() {
                return Err(
                    "ImplicitCurve needs a point count that determines a polynomial".into(),
                );
            }
            let mut points = Vec::with_capacity(args.len());
            for argument in args {
                if let Some(point) = c.id(argument).filter(|&id| c.kind(id) == Kind::Point) {
                    points.push(point);
                } else {
                    let hidden = format!("\0implicit{}", c.len());
                    if !crate::expr::argument_object(c, argument, &hidden, Kind::Point) {
                        return Err(format!("expected a point, got `{argument}`"));
                    }
                    points.push(c.id(&hidden).expect("resolved point"));
                }
            }
            let hidden = format!("\0implicit{}", c.len());
            Source::Points(crate::expr::list_of_objects(c, &hidden, points)?)
        };
        let mut record = Record::new(source);
        if let Source::LocusEquation(definition) = source {
            record.construction_parents = definition.parents(c);
        }
        let id = add(c, label, record).map_err(|e| e.to_string())?;
        c.set_equation_form(id, crate::kernel::EquationForm::Implicit)
            .map_err(|e| e.to_string())?;
        if let Source::LocusEquation(locus_equation::Definition::Condition { boolean, mover }) =
            source
        {
            if locus_equation::Definition::reaches_condition_adapter(c, boolean, mover) {
                let _ = crate::expr::replace_distance_operands(c, boolean);
            }
        }
        Ok(id)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

fn through_points(c: &Construction, list: Id) -> Option<Coefficients> {
    let list = c.elements(list)?;
    let degree = interpolation_degree(list.len())?;
    let points = list
        .iter()
        .take(MAX_POINTS)
        .map(|element| match element {
            Element::Value(Kind::Point, Value::Point { x, y }) => Some((x, y)),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;

    let powers: Vec<_> = (0..=degree)
        .flat_map(|i| (0..=degree - i).map(move |j| (i, j)))
        .collect();
    let rows: Vec<Vec<f64>> = points
        .iter()
        .map(|&(x, y)| {
            powers
                .iter()
                .map(|&(i, j)| x.powi(i as i32) * y.powi(j as i32))
                .collect()
        })
        .collect();
    if rows.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    // The lower-degree retry uses cached projection coordinates. For ordinary
    // 2D points those coordinates are all zero, so each retry is singular.
    let solution = (0..powers.len()).find_map(|fixed| solve(&rows, fixed))?;
    let mut coefficients = vec![vec![0.0; degree + 1]; degree + 1];
    for (&(i, j), coefficient) in powers.iter().zip(solution) {
        if coefficient.abs() >= crate::tol::STANDARD_PRECISION {
            coefficients[i][j] = coefficient;
        }
    }
    points
        .iter()
        .all(|&(x, y)| {
            crate::plot::implicit::evaluate(&coefficients, x, y).abs() < crate::tol::MIN_PRECISION
        })
        .then_some(coefficients)
}

/// Solves the square system of `rows` without the column `fixed`, whose
/// coefficient is 1, as `GeoImplicitCurve.throughPoints` does: the LU
/// decomposition of Apache Commons Math (`LUDecomposition`, Crout with
/// partial pivoting and a singularity threshold of 1e-11), in its order of
/// operations so that the coefficients agree to the last bit.
fn solve(rows: &[Vec<f64>], fixed: usize) -> Option<Vec<f64>> {
    const SINGULARITY_THRESHOLD: f64 = 1e-11;
    let n = rows.len();
    let mut lu: Vec<Vec<f64>> = rows
        .iter()
        .map(|row| {
            let mut coefficients = row.clone();
            coefficients.remove(fixed);
            coefficients
        })
        .collect();
    let b: Vec<f64> = rows.iter().map(|row| -row[fixed]).collect();
    let mut permutation: Vec<usize> = (0..n).collect();
    for col in 0..n {
        for row in 0..col {
            let mut sum = lu[row][col];
            for i in 0..row {
                sum -= lu[row][i] * lu[i][col];
            }
            lu[row][col] = sum;
        }
        let mut max = col;
        let mut largest = f64::NEG_INFINITY;
        for row in col..n {
            let mut sum = lu[row][col];
            for i in 0..col {
                sum -= lu[row][i] * lu[i][col];
            }
            lu[row][col] = sum;
            if sum.abs() > largest {
                largest = sum.abs();
                max = row;
            }
        }
        if lu[max][col].abs() < SINGULARITY_THRESHOLD || !lu[max][col].is_finite() {
            return None;
        }
        if max != col {
            lu.swap(max, col);
            permutation.swap(max, col);
        }
        let diagonal = lu[col][col];
        for row in lu.iter_mut().take(n).skip(col + 1) {
            row[col] /= diagonal;
        }
    }
    let mut result: Vec<f64> = permutation.iter().map(|&row| b[row]).collect();
    for col in 0..n {
        let value = result[col];
        for i in col + 1..n {
            result[i] -= value * lu[i][col];
        }
    }
    for col in (0..n).rev() {
        result[col] /= lu[col][col];
        let value = result[col];
        for i in 0..col {
            result[i] -= value * lu[i][col];
        }
    }
    if result.iter().any(|v| !v.is_finite()) {
        return None;
    }
    result.insert(fixed, 1.0);
    Some(result)
}

pub(crate) fn asymptote_command(
    c: &mut Construction,
    label: &str,
    input: &str,
) -> Option<Result<Id, String>> {
    let ("Asymptote", args) = crate::script::split_call(input)? else {
        return None;
    };
    let [argument] = args.as_slice() else {
        return None;
    };
    let curve = c
        .id(argument)
        .filter(|&id| c.kind(id) == Kind::ImplicitCurve)?;
    let nodes = [Node::Obj(curve), Node::FunctionAsymptotes(0)];
    let Some(parsed) =
        crate::expr::reparse(c, Kind::List, &nodes, &[Lit::default(), Lit::default()], 1)
    else {
        return Some(Err("cannot build an implicit asymptote list".into()));
    };
    Some(crate::expr::add(c, label, parsed, Kind::List))
}
