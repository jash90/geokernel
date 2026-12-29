// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoCurveCartesianND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Function.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The coordinate expressions of the image of a Cartesian curve.
//!
//! GeoGebra copies the source curve into its image and transforms the
//! copied coordinate trees (`GeoCurveCartesian.translate`, `dilate`,
//! `mirror` and `rotate`), so the value string of the image shows them.
//! The kernel keeps no tree for an image; the text rebuilds it from the
//! trees of the source and the transformations as they are now.

use crate::algo::measure::MeasureDef;
use crate::algo::transform::{Map, TransformDef};
use crate::algo::vector::matrix::Matrix;
use crate::algo::vector::VectorDef;
use crate::algo::{analysis::AnalysisDef, calculus};
use crate::expr::list::ImageTransform;
use crate::expr::{shift_children, types, Bin, Entry, IfMode, Lit, Node, Parsed, NONE};
use crate::kernel::{Construction, Def, Id, Kind};
use std::rc::Rc;

/// The most nodes the rebuilt trees of an image may have.
const MAX_NODES: usize = 4096;
/// The longest chain of images read back to a `Curve` command.
const MAX_LINKS: u8 = 32;

/// A coordinate tree: subtrees of the source curve with transformations
/// applied over them.
#[derive(Clone)]
enum Tree<'a> {
    /// A subtree of a coordinate function of the source curve.
    Source(Source<'a>, u32),
    Num(f64),
    /// GeoGebra's `MinusOne`, which `ExpressionNode.multiply` puts in front.
    MinusOne,
    /// A number object (`AlgoDilate` passes its factor).
    Obj(Id),
    /// The parameter of a function graph or polygonal boundary.
    Var,
    /// The change of slope at a boundary vertex, abs(t - knot).
    AbsAt(u32),
    Bin(Bin, Box<Tree<'a>>, Box<Tree<'a>>),
    If(IfMode, Box<Tree<'a>>, Box<Tree<'a>>, Option<Box<Tree<'a>>>),
}

#[derive(Clone)]
enum Source<'a> {
    Borrowed(&'a Entry),
    Built(Rc<Entry>),
}

impl Source<'_> {
    fn entry(&self) -> &Entry {
        match self {
            Self::Borrowed(entry) => entry,
            Self::Built(entry) => entry,
        }
    }
}

impl<'a> Tree<'a> {
    fn borrowed(entry: &'a Entry) -> Self {
        Self::Source(Source::Borrowed(entry), entry.root)
    }

    fn built(entry: Entry) -> Self {
        let root = entry.root;
        Self::Source(Source::Built(Rc::new(entry)), root)
    }
}

struct Builder<'a> {
    c: &'a Construction,
    /// Nodes made so far, against [`MAX_NODES`].
    made: usize,
    /// A function graph or polygonal boundary introduces the parameter `t`.
    graph: bool,
}

impl<'a> Builder<'a> {
    fn charge(&mut self, n: usize) -> Option<()> {
        self.made += n;
        (self.made <= MAX_NODES).then_some(())
    }

    fn bin(&mut self, op: Bin, a: Tree<'a>, b: Tree<'a>) -> Option<Tree<'a>> {
        self.charge(1)?;
        Some(Tree::Bin(op, Box::new(a), Box::new(b)))
    }

    fn graph_coordinates(&mut self, id: Id) -> Option<[Tree<'a>; 2]> {
        let function = crate::expr::function_object_entry(self.c, id)?;
        self.graph = true;
        Some([Tree::Var, Tree::borrowed(function)])
    }

    /// GeoCurveCartesianND.setFromPolyLine and buildAbsExpression. Each
    /// vertex contributes half the change in slope times abs(t - knot).
    fn boundary(&mut self, id: Id, closed: bool) -> Option<[Tree<'a>; 2]> {
        let mut work = MAX_NODES - self.made;
        let vertices = self.c.vertices_with_work(id, &mut work)?;
        self.made = MAX_NODES - work;
        // The coordinate tree grows one nested addition per segment. Leave
        // room for the maps applied to it and bound recursive tree copies.
        if !(2..=crate::expr::parse::MAX_NESTING as usize).contains(&vertices.len()) {
            return None;
        }
        let points = vertices.collect::<Option<Vec<_>>>()?;
        self.graph = true;
        let coordinate = |builder: &mut Self, get: fn((f64, f64)) -> f64| {
            let first = get(points[0]);
            let mut value = Tree::Num(first);
            if points.len() == 2 {
                let slope = Tree::Num(get(points[1]) - first);
                let term = builder.bin(Bin::Mul, slope, Tree::Var)?;
                return builder.plus(value, term);
            }
            let mut cumulative = 0.0;
            let mut sum = 0.0;
            let mut knot = 0;
            let mut previous = points[0];
            for &point in points[1..].iter().chain(closed.then_some(&points[0])) {
                if point == previous {
                    continue;
                }
                let coefficient = 0.5 * get(point) - 0.5 * get(previous) - cumulative;
                sum += coefficient * f64::from(knot);
                cumulative += coefficient;
                let absolute = Tree::AbsAt(knot);
                builder.charge(size(&absolute))?;
                let term = builder.multiply(absolute, coefficient)?;
                value = builder.plus(value, term)?;
                previous = point;
                knot += 1;
            }
            let linear = builder.bin(Bin::Mul, Tree::Var, Tree::Num(cumulative))?;
            value = builder.plus(value, linear)?;
            builder.plus(value, Tree::Num(-sum))
        };
        Some([coordinate(self, |p| p.0)?, coordinate(self, |p| p.1)?])
    }

    /// The constant a tree is, if it is a `MyDouble`
    /// (`ExpressionNode.isConstantDouble`).
    fn constant(tree: &Tree<'_>) -> Option<f64> {
        match *tree {
            Tree::Num(x) => Some(x),
            Tree::MinusOne => Some(-1.0),
            Tree::Source(ref e, i) => match e.entry().nodes[i as usize] {
                Node::Num(x) => Some(x),
                Node::MinusOne => Some(-1.0),
                _ => None,
            },
            _ => None,
        }
    }

    /// The operation at the top of a tree with its two sides.
    fn split(tree: &Tree<'a>) -> Option<(Bin, Tree<'a>, Tree<'a>)> {
        match tree {
            Tree::Bin(op, a, b) => Some((*op, (**a).clone(), (**b).clone())),
            Tree::Source(e, i) => match e.entry().nodes[*i as usize] {
                Node::Bin(op @ (Bin::Add | Bin::Sub | Bin::Mul), a, b) => {
                    Some((op, Tree::Source(e.clone(), a), Tree::Source(e.clone(), b)))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// `Function.translateY`: the tree shifted up by `v`, folded into a
    /// constant or into the right side of a sum or a difference.
    fn translate(&mut self, tree: Tree<'a>, v: f64) -> Option<Tree<'a>> {
        // a constant leaf other than the variable (`NumberValue`)
        let leaf = match tree {
            Tree::Obj(id) => self.c.number(id),
            Tree::Source(ref e, i) => match e.entry().nodes[i as usize] {
                Node::Obj(id) if matches!(self.c.kind(id), Kind::Number | Kind::Angle) => {
                    self.c.number(id)
                }
                _ => Self::constant(&tree),
            },
            _ => Self::constant(&tree),
        };
        if let Some(x) = leaf {
            return Some(Tree::Num(check_decimal_fraction(x + v)));
        }
        let conditional = match &tree {
            Tree::Source(entry, root) => match entry.entry().nodes[*root as usize] {
                Node::If(mode, condition, yes, no) => {
                    let source = |node| Box::new(Tree::Source(entry.clone(), node));
                    Some((
                        mode,
                        source(condition),
                        source(yes),
                        (no != NONE).then(|| source(no)),
                    ))
                }
                _ => None,
            },
            Tree::If(mode, condition, yes, no) => {
                Some((*mode, condition.clone(), yes.clone(), no.clone()))
            }
            _ => None,
        };
        if let Some((mode, condition, yes, no)) = conditional {
            self.charge(1)?;
            let yes = Box::new(self.translate(*yes, v)?);
            let no = match no {
                Some(no) => Some(Box::new(self.translate(*no, v)?)),
                None => None,
            };
            return Some(Tree::If(mode, condition, yes, no));
        }
        if let Some((op, a, b)) = Self::split(&tree) {
            let shifted = match op {
                Bin::Mul if Self::constant(&a) == Some(-1.0) => Some(-v),
                Bin::Add => Some(v),
                Bin::Sub => Some(-v),
                _ => None,
            };
            if let Some(shift) = shifted {
                let b = self.translate(b, shift)?;
                return self.bin(op, a, b);
            }
        }
        // `addNumber`
        if v == 0.0 {
            Some(tree)
        } else if v > 0.0 {
            self.bin(Bin::Add, tree, Tree::Num(v))
        } else {
            self.bin(Bin::Sub, tree, Tree::Num(-v))
        }
    }

    /// `ExpressionNode.multiply(v)` of `tree`.
    fn multiply(&mut self, tree: Tree<'a>, v: f64) -> Option<Tree<'a>> {
        let this = Self::constant(&tree);
        if v == 0.0 || this == Some(1.0) {
            return Some(Tree::Num(v));
        }
        if v == 1.0 || this == Some(0.0) {
            return Some(tree);
        }
        let left = if v == -1.0 {
            Tree::MinusOne
        } else {
            Tree::Num(v)
        };
        self.bin(Bin::Mul, left, tree)
    }

    /// `ExpressionNode.plus(v)` of `tree`.
    fn plus(&mut self, tree: Tree<'a>, v: Tree<'a>) -> Option<Tree<'a>> {
        if Self::constant(&v) == Some(0.0) {
            return Some(tree);
        }
        if Self::constant(&tree) == Some(0.0) {
            return Some(v);
        }
        self.bin(Bin::Add, tree, v)
    }

    fn translate_both(
        &mut self,
        [x, y]: [Tree<'a>; 2],
        (vx, vy): (f64, f64),
    ) -> Option<[Tree<'a>; 2]> {
        Some([self.translate(x, vx)?, self.translate(y, vy)?])
    }

    /// `GeoCurveCartesian.dilate`: the ratio times the coordinates about
    /// the centre.
    fn dilate(
        &mut self,
        xy: [Tree<'a>; 2],
        ratio: Tree<'a>,
        (px, py): (f64, f64),
    ) -> Option<[Tree<'a>; 2]> {
        let [x, y] = self.translate_both(xy, (-px, -py))?;
        let x = self.bin(Bin::Mul, ratio.clone(), x)?;
        let y = self.bin(Bin::Mul, ratio, y)?;
        self.translate_both([x, y], (px, py))
    }

    /// `GeoCurveCartesian.matrixTransform(a, b, c, d)`.
    fn matrix(&mut self, [x, y]: [Tree<'a>; 2], [a, b, c, d]: [f64; 4]) -> Option<[Tree<'a>; 2]> {
        self.charge(2 * (size(&x) + size(&y)))?;
        let xa = self.multiply(x.clone(), a)?;
        let yb = self.multiply(y.clone(), b)?;
        let xc = self.multiply(x, c)?;
        let yd = self.multiply(y, d)?;
        Some([self.plus(xa, yb)?, self.plus(xc, yd)?])
    }

    fn rotate(&mut self, xy: [Tree<'a>; 2], phi: f64) -> Option<[Tree<'a>; 2]> {
        let (sin, cos) = phi.sin_cos();
        self.matrix(xy, [cos, -sin, sin, cos])
    }

    fn apply(&mut self, xy: [Tree<'a>; 2], transform: &ImageTransform) -> Option<[Tree<'a>; 2]> {
        match *transform {
            ImageTransform::Dilate { ratio, center } => self.dilate(xy, Tree::Num(ratio), center),
            ImageTransform::Affine(Map::Translate { x, y }) => self.translate_both(xy, (x, y)),
            ImageTransform::Matrix(matrix) => self.apply_matrix(xy, matrix),
            // `mirror(P)` is `dilate(-1, P)`
            ImageTransform::Affine(Map::Point { qx, qy }) => {
                self.dilate(xy, Tree::Num(-1.0), (qx, qy))
            }
            ImageTransform::Affine(Map::Rotate { phi, qx, qy }) => {
                let xy = self.translate_both(xy, (-qx, -qy))?;
                let xy = self.rotate(xy, phi)?;
                self.translate_both(xy, (qx, qy))
            }
            // `mirror(GeoLineND)` for the line `a x + b y + c = 0`
            ImageTransform::Affine(Map::Line { a, b, c }) => {
                let (qx, qy) = if a.abs() > b.abs() {
                    (c / a, 0.0)
                } else {
                    (0.0, c / b)
                };
                let xy = self.translate_both(xy, (qx, qy))?;
                let (sin, cos) = (2.0 * (-a).atan2(b)).sin_cos();
                let xy = self.matrix(xy, [cos, sin, sin, -cos])?;
                self.translate_both(xy, (-qx, -qy))
            }
            ImageTransform::Affine(Map::Matrix { qx, qy, m }) => {
                let xy = self.translate_both(xy, (qx, qy))?;
                let xy = self.matrix(xy, m)?;
                self.translate_both(xy, (-qx, -qy))
            }
            ImageTransform::Invert { center, radius } => self.invert(xy, center, radius),
            _ => None,
        }
    }

    /// `GeoCurveCartesian.matrixTransform` in Cartesian or homogeneous coordinates.
    fn apply_matrix(&mut self, xy: [Tree<'a>; 2], matrix: Matrix) -> Option<[Tree<'a>; 2]> {
        let [a, b, c, d, e, f, g, h, i] = matrix.data();
        if matrix.size() == 2 {
            return self.matrix(xy, [a, b, c, d]);
        }
        self.charge(2 * (size(&xy[0]) + size(&xy[1])))?;
        let [x, y] = self.matrix(xy.clone(), [a, b, d, e])?;
        let x = self.plus(x, Tree::Num(c))?;
        let y = self.plus(y, Tree::Num(f))?;
        let [u, v] = xy;
        let left = self.multiply(u, g)?;
        let right = self.multiply(v, h)?;
        let z = self.plus(left, right)?;
        let z = self.plus(z, Tree::Num(i))?;
        self.charge(size(&z))?;
        Some([self.bin(Bin::Div, x, z.clone())?, self.bin(Bin::Div, y, z)?])
    }

    /// `GeoCurveCartesianND.applyCircleInversion`.
    fn invert(
        &mut self,
        xy: [Tree<'a>; 2],
        (cx, cy): (f64, f64),
        radius: f64,
    ) -> Option<[Tree<'a>; 2]> {
        let [x, y] = self.translate_both(xy, (-cx, -cy))?;
        self.charge(size(&x) + size(&y))?;
        let xx = self.bin(Bin::Pow, x.clone(), Tree::Num(2.0))?;
        let yy = self.bin(Bin::Pow, y.clone(), Tree::Num(2.0))?;
        let norm = self.plus(xx, yy)?;
        let scale = self.bin(Bin::Div, Tree::Num(radius * radius), norm)?;
        self.charge(size(&scale))?;
        let x = self.bin(Bin::Mul, scale.clone(), x)?;
        let y = self.bin(Bin::Mul, scale, y)?;
        self.translate_both([x, y], (cx, cy))
    }

    /// The coordinate trees of the curve `id`, the images it is read
    /// through applied.
    fn coordinates(&mut self, id: Id, links: u8) -> Option<[Tree<'a>; 2]> {
        let links = links.checked_sub(1)?;
        let c = self.c;
        let id = c.conditional_source(id)?;
        match c.def(id) {
            Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) => {
                let tree = |coordinate: u32| match c.def(Id(coordinate as usize)) {
                    Def::Expr(def) => {
                        let e = crate::expr::entry(c, def);
                        Some(Tree::borrowed(e))
                    }
                    _ => None,
                };
                Some([tree(coordinates[0])?, tree(coordinates[1])?])
            }
            Def::Analysis(AnalysisDef::Spline(input)) => {
                let (x, y) = calculus::spline_coordinates(c, id, input)?;
                Some([x, y].map(|mut entry| {
                    entry.curve_parameter = Some("t".into());
                    Tree::built(entry)
                }))
            }
            Def::Analysis(AnalysisDef::ParametricDerivative(_))
            | Def::Calculus(calculus::CalculusDef::CurveDerivative { .. }) => {
                let parameter = calculus::curve_parameter(c, id)?;
                let coordinates = calculus::parametric_derivative_coordinates(c, id)?;
                Some(coordinates.map(|mut entry| {
                    entry.curve_parameter = Some(parameter.into());
                    Tree::built(entry)
                }))
            }
            Def::Transform(TransformDef::Dilate {
                kind: Kind::Curve,
                src,
                factor,
                center,
            }) => {
                let xy = self.coordinates(src, links)?;
                let center = match center {
                    Some(point) => c.point(point)?,
                    None => (0.0, 0.0),
                };
                // a factor typed in the command is an unlabelled number,
                // which prints as a constant
                let factor = if is_helper(c.label(factor)) {
                    Tree::Num(c.number(factor)?)
                } else {
                    Tree::Obj(factor)
                };
                self.dilate(xy, factor, center)
            }
            Def::Vector(VectorDef::ApplyMatrix { matrix, src, kind }) => {
                let xy = match kind {
                    Kind::Curve => self.coordinates(src, links)?,
                    Kind::Function => self.graph_coordinates(src)?,
                    _ => return None,
                };
                let matrix = Matrix::read_numbers(c.elements(matrix)?)?;
                self.apply_matrix(xy, matrix)
            }
            Def::Expr(_) => {
                let slot = crate::expr::element_slot(c, id)?;
                match slot.image() {
                    Some(image) if image.kind == Kind::Curve => {
                        let mut xy = self.coordinates(image.source, links)?;
                        for transform in image.transforms() {
                            xy = self.apply(xy, transform)?;
                        }
                        Some(xy)
                    }
                    Some(image) if matches!(image.kind, Kind::Polygon | Kind::PolyLine) => {
                        let xy = self.boundary(image.source, image.kind == Kind::Polygon)?;
                        image
                            .transforms()
                            .try_fold(xy, |xy, transform| self.apply(xy, transform))
                    }
                    Some(image) if image.kind == Kind::Function => {
                        let xy = self.graph_coordinates(image.source)?;
                        let mut transforms = image.transforms();
                        // The first transformation must convert the function
                        // to a curve, so its original variable becomes t.
                        let first = transforms.next()?;
                        if crate::algo::curve::keeps_function(first) {
                            return None;
                        }
                        transforms.try_fold(self.apply(xy, first)?, |xy, transform| {
                            self.apply(xy, transform)
                        })
                    }
                    Some(_) => None,
                    None => self.coordinates(slot.object_id()?, links),
                }
            }
            _ => None,
        }
    }
}

/// Whether a label is that of a hidden helper object.
fn is_helper(label: &str) -> bool {
    label.is_empty() || label.starts_with('\0')
}

fn size(tree: &Tree<'_>) -> usize {
    match tree {
        Tree::AbsAt(0) => 2,
        Tree::AbsAt(_) => 4,
        Tree::Bin(_, a, b) => 1 + size(a) + size(b),
        Tree::If(_, condition, yes, no) => {
            1 + size(condition) + size(yes) + no.as_deref().map_or(0, size)
        }
        _ => 1,
    }
}

/// `DoubleUtil.checkDecimalFraction`: a value within `STANDARD_PRECISION`
/// of five decimals is rounded to them.
pub(super) fn check_decimal_fraction(x: f64) -> f64 {
    let fraction = x * 1e5;
    let round = (fraction + 0.5).floor();
    if (fraction - round).abs() <= crate::tol::STANDARD_PRECISION {
        round / 1e5
    } else {
        x
    }
}

/// Puts a tree into one arena.
struct Arena<'a> {
    nodes: Vec<Node>,
    lits: Vec<Lit>,
    sources: Vec<(&'a Entry, u32)>,
}

impl<'a> Arena<'a> {
    fn push(&mut self, node: Node, lit: Lit) -> Option<u32> {
        if self.nodes.len() >= MAX_NODES {
            return None;
        }
        self.nodes.push(node);
        self.lits.push(lit);
        Some(self.nodes.len() as u32 - 1)
    }

    fn copy(&mut self, entry: &'a Entry, root: u32) -> Option<u32> {
        for &(source, offset) in &self.sources {
            if std::ptr::eq(source, entry) {
                return Some(offset + root);
            }
        }
        if entry.nodes.len() > MAX_NODES - self.nodes.len() {
            return None;
        }
        let offset = self.nodes.len() as u32;
        self.nodes.extend(entry.nodes.iter().map(|&node| {
            let mut node = node;
            shift_children(&mut node, offset);
            node
        }));
        self.lits.extend_from_slice(&entry.lits);
        self.sources.push((entry, offset));
        Some(offset + root)
    }

    fn put(&mut self, tree: &'a Tree<'_>) -> Option<u32> {
        match tree {
            Tree::Source(e, i) => self.copy(e.entry(), *i),
            Tree::Num(x) => self.push(Node::Num(*x), Lit::default()),
            Tree::MinusOne => self.push(Node::MinusOne, Lit::default()),
            Tree::Obj(id) => self.push(Node::Obj(*id), Lit::default()),
            Tree::Var => self.push(Node::Var, Lit::default()),
            Tree::AbsAt(knot) => {
                let mut arg = self.push(Node::Var, Lit::Plain)?;
                if *knot != 0 {
                    let offset = self.push(Node::Num(f64::from(*knot)), Lit::Plain)?;
                    arg = self.push(Node::Bin(Bin::Sub, arg, offset), Lit::Plain)?;
                }
                self.push(Node::Un(crate::expr::Un::Abs, arg), Lit::Plain)
            }
            Tree::Bin(op, a, b) => {
                let a = self.put(a)?;
                let b = self.put(b)?;
                self.push(Node::Bin(*op, a, b), Lit::default())
            }
            Tree::If(mode, condition, yes, no) => {
                let condition = self.put(condition)?;
                let yes = self.put(yes)?;
                let no = match no {
                    Some(no) => self.put(no)?,
                    None => NONE,
                };
                self.push(Node::If(*mode, condition, yes, no), Lit::default())
            }
        }
    }
}

/// The function entry of one rebuilt coordinate.
fn entry(c: &Construction, tree: &Tree<'_>, graph: bool) -> Option<Entry> {
    let mut arena = Arena {
        nodes: Vec::new(),
        lits: Vec::new(),
        sources: Vec::new(),
    };
    let root = arena.put(tree)?;
    let (tys, depth, cost, vars) = types::check(c, &arena.nodes, root).ok()?;
    let source = arena.sources.first().map(|&(entry, _)| entry);
    let mut rebuilt = Entry::new(
        c,
        Parsed {
            nodes: arena.nodes,
            lits: arena.lits,
            tys,
            root,
            parents: source.map(|e| e.parents.clone()).unwrap_or_default(),
            inputs: source.map(|e| e.inputs.clone()).unwrap_or_default(),
            uses_var: false,
            uses_y: false,
            depth: depth[root as usize],
            cost: cost[root as usize],
            vars: vars[root as usize],
        },
        true,
    );
    if graph {
        rebuilt.curve_parameter = Some("t".into());
    } else if let Some(source) = source {
        rebuilt.curve_parameter = source.curve_parameter.clone();
        rebuilt.take_variable(c, source);
    }
    Some(rebuilt)
}

/// The coordinate functions of the image of a curve, rebuilt, or `None`
/// for a curve that is no image of a `Curve` command under translations,
/// dilations, rotations and mirrors in points and lines.
pub(super) fn image_coordinates(c: &Construction, id: Id) -> Option<[Entry; 2]> {
    if matches!(c.def(id), Def::Measure(MeasureDef::CartesianCurve { .. })) {
        return None;
    }
    if let Def::Analysis(AnalysisDef::Spline(input)) = c.def(id) {
        // `AlgoSpline` writes its pieces as functions of `t`
        let (x, y) = crate::algo::calculus::spline_coordinates(c, id, input)?;
        return Some([x, y].map(|mut e| {
            e.curve_parameter = Some("t".into());
            e
        }));
    }
    let mut builder = Builder {
        c,
        made: 0,
        graph: false,
    };
    let [x, y] = builder.coordinates(id, MAX_LINKS)?;
    Some([entry(c, &x, builder.graph)?, entry(c, &y, builder.graph)?])
}

#[cfg(test)]
mod tests {
    use crate::{kernel::text::ValueTemplate, script, Value};

    #[test]
    fn inverted_polygon_writes_its_piecewise_coordinates_in_the_xml_template() {
        let c = script::load("a = Reflect[ Polygon[(1,1),(2,1/2),4], x^2+y^2=1 ]").unwrap();
        let id = c.id("a").unwrap();
        assert_eq!(
            c.value(id),
            Value::Curve {
                start: 0.0,
                end: 4.0
            }
        );
        let x = "1 + (0.5 * abs(t)) + (-0.25 * abs(t - 1)) + (-0.7499999999999999 * abs(t - 2)) + (0.24999999999999978 * abs(t - 3)) + (t * (-0.2500000000000001)) + 1";
        let y = "1 + (-0.25 * abs(t)) + (0.75 * abs(t - 1)) + (-0.25 * abs(t - 2)) + (-0.75 * abs(t - 3)) + (t * (-0.5)) + 2";
        let scale = format!("1 / (({x})^(2) + ({y})^(2))");
        assert_eq!(
            c.template_value_string(id, ValueTemplate::Xml),
            Some(format!("(({scale} * ({x})), ({scale} * ({y})))"))
        );
    }

    #[test]
    fn inverted_polyline_text_tracks_its_vertices_without_a_closing_segment() {
        let mut c =
            script::load("A=(1,1)\nB=(3,2)\nC=(2,3)\np=PolyLine(A,B,C)\na=Reflect(p,x^2+y^2=1)")
                .unwrap();
        let id = c.id("a").unwrap();
        let before = c.template_value_string(id, ValueTemplate::Xml).unwrap();
        assert!(before.contains("abs(t - 1)") && !before.contains("abs(t - 2)"));
        c.move_point(c.id("B").unwrap(), 4.0, 3.0).unwrap();
        let after = c.template_value_string(id, ValueTemplate::Xml).unwrap();
        assert_ne!(before, after);
        assert!(after.contains("1.5 * abs(t)"));
    }
}
