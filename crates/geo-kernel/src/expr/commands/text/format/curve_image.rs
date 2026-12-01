// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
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

use crate::algo::analysis::AnalysisDef;
use crate::algo::measure::MeasureDef;
use crate::algo::transform::{Map, TransformDef};
use crate::algo::vector::matrix::Matrix;
use crate::algo::vector::VectorDef;
use crate::expr::list::ImageTransform;
use crate::expr::{children, map_children, types, Bin, Entry, Lit, Node, Parsed};
use crate::kernel::{Construction, Def, Id, Kind};

/// The most nodes the rebuilt trees of an image may have.
const MAX_NODES: usize = 4096;
/// The longest chain of images read back to a `Curve` command.
const MAX_LINKS: u8 = 32;

/// A coordinate tree: subtrees of the source curve with transformations
/// applied over them.
#[derive(Clone)]
enum Tree<'a> {
    /// A subtree of a coordinate function of the source curve.
    Source(&'a Entry, u32),
    Num(f64),
    /// GeoGebra's `MinusOne`, which `ExpressionNode.multiply` puts in front.
    MinusOne,
    /// A number object (`AlgoDilate` passes its factor).
    Obj(Id),
    /// The parameter of the curve of a function graph.
    Var,
    Bin(Bin, Box<Tree<'a>>, Box<Tree<'a>>),
}

struct Builder<'a> {
    c: &'a Construction,
    /// Nodes made so far, against [`MAX_NODES`].
    made: usize,
    /// Whether the trees start from a function graph, whose variable is
    /// renamed `t` (`GeoFunction.toGeoCurveCartesian`).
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

    /// The constant a tree is, if it is a `MyDouble`
    /// (`ExpressionNode.isConstantDouble`).
    fn constant(tree: &Tree<'_>) -> Option<f64> {
        match *tree {
            Tree::Num(x) => Some(x),
            Tree::MinusOne => Some(-1.0),
            Tree::Source(e, i) => match e.nodes[i as usize] {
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
            Tree::Source(e, i) => match e.nodes[*i as usize] {
                Node::Bin(op @ (Bin::Add | Bin::Sub | Bin::Mul), a, b) => {
                    Some((op, Tree::Source(e, a), Tree::Source(e, b)))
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
            Tree::Source(e, i) => match e.nodes[i as usize] {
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
            _ => None,
        }
    }

    /// `ApplyMatrix` with a 2 by 2 matrix.
    fn apply_matrix(&mut self, xy: [Tree<'a>; 2], matrix: Matrix) -> Option<[Tree<'a>; 2]> {
        let [a, b, c, d, ..] = matrix.data();
        (matrix.size() == 2).then_some(())?;
        self.matrix(xy, [a, b, c, d])
    }

    /// The coordinate trees of the curve `id`, the images it is read
    /// through applied.
    fn coordinates(&mut self, id: Id, links: u8) -> Option<[Tree<'a>; 2]> {
        let links = links.checked_sub(1)?;
        let c = self.c;
        match c.def(id) {
            Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) => {
                let tree = |coordinate: u32| match c.def(Id(coordinate as usize)) {
                    Def::Expr(def) => {
                        let e = crate::expr::entry(c, def);
                        Some(Tree::Source(e, e.root))
                    }
                    _ => None,
                };
                Some([tree(coordinates[0])?, tree(coordinates[1])?])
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
                    Kind::Function => {
                        let e = crate::expr::function_object_entry(c, src)?;
                        self.graph = true;
                        [Tree::Var, Tree::Source(e, e.root)]
                    }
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
        Tree::Bin(_, a, b) => 1 + size(a) + size(b),
        _ => 1,
    }
}

/// `DoubleUtil.checkDecimalFraction`: a value within `STANDARD_PRECISION`
/// of five decimals is rounded to them.
fn check_decimal_fraction(x: f64) -> f64 {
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
    source: Option<&'a Entry>,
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

    fn copy(&mut self, e: &'a Entry, i: u32, depth: u32) -> Option<u32> {
        if depth > crate::expr::MAX_DEPTH {
            return None;
        }
        self.source.get_or_insert(e);
        let node = e.nodes[i as usize];
        if matches!(
            node,
            Node::List(..) | Node::CellRange(..) | Node::TextCmd(..) | Node::Call(..)
        ) {
            // contiguous children are not rebuilt here
            return None;
        }
        let old: Vec<u32> = children(&node).collect();
        let copied = old
            .iter()
            .map(|&child| self.copy(e, child, depth + 1))
            .collect::<Option<Vec<_>>>()?;
        let mut copy = node;
        map_children(&mut copy, |child| {
            copied[old.iter().position(|&old| old == child).expect("a child")]
        });
        self.push(copy, e.lits[i as usize].clone())
    }

    fn put(&mut self, tree: &Tree<'a>, depth: u32) -> Option<u32> {
        match tree {
            Tree::Source(e, i) => self.copy(e, *i, depth),
            Tree::Num(x) => self.push(Node::Num(*x), Lit::default()),
            Tree::MinusOne => self.push(Node::MinusOne, Lit::default()),
            Tree::Obj(id) => self.push(Node::Obj(*id), Lit::default()),
            Tree::Var => self.push(Node::Var, Lit::default()),
            Tree::Bin(op, a, b) => {
                let a = self.put(a, depth + 1)?;
                let b = self.put(b, depth + 1)?;
                self.push(Node::Bin(*op, a, b), Lit::default())
            }
        }
    }
}

/// The function entry of one rebuilt coordinate.
fn entry(c: &Construction, tree: &Tree<'_>, graph: bool) -> Option<Entry> {
    let mut arena = Arena {
        nodes: Vec::new(),
        lits: Vec::new(),
        source: None,
    };
    let root = arena.put(tree, 0)?;
    let (tys, depth, cost, vars) = types::check(c, &arena.nodes, root).ok()?;
    let source = arena.source;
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
        let (x, y) = crate::algo::calculus::spline_coordinates(c, input)?;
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
