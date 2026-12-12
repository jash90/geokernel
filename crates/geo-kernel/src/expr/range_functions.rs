//! Numeric ranges in expressions with a free variable produce a list of
//! functions. A pair of coordinates shares one row index across both trees.
//! Only fixed-length ranges may be unrolled into construction objects.

use super::{
    add, entry, function, list_of_objects, numeric_function, parse, reparse, reserve_work,
    set_function_parameter_name, two_variable_function, Bin, Elem, ListOp, Lit, Node, Parsed, Ty,
    NONE,
};
use crate::algo::measure::MeasureDef;
use crate::{Construction, Def, Id, Kind};

/// Bound the total tree size, as for expansion of a product of functions.
const MAX_NODES: usize = 4096;

fn bounds(nodes: &[Node], root: usize) -> Option<(f64, f64)> {
    let Node::Range(a, b, NONE) = nodes[root] else {
        return None;
    };
    let (Node::Num(a), Node::Num(b)) = (*nodes.get(a as usize)?, *nodes.get(b as usize)?) else {
        return None;
    };
    // Keep every unit step exactly representable and leave non-integral
    // endpoints to the regular range evaluator.
    let integer = |n: f64| n.fract() == 0.0 && n.abs() < (1u64 << 53) as f64;
    (integer(a) && integer(b)).then_some((a, b))
}

fn length(c: &Construction, trees: &[&Parsed]) -> Option<usize> {
    let mut length = None;
    let mut size = 0;
    let mut work = 0;
    for tree in trees {
        size += tree.nodes.len();
        work += tree.cost;
        if size > MAX_NODES || tree.depth > parse::MAX_NESTING {
            return None;
        }
        for (i, &node) in tree.nodes.iter().enumerate() {
            if !matches!(tree.tys[i], Ty::List(_)) {
                // A scalar consumer (Sum, a list comparison, ...) must see
                // the entire list, not the current element.
                if super::children(&node)
                    .any(|child| matches!(tree.tys[child as usize], Ty::List(_)))
                {
                    return None;
                }
                continue;
            }
            if tree.tys[i] != Ty::List(Elem::Num) {
                return None;
            }
            let (a, b) = match node {
                Node::Range(..) => bounds(&tree.nodes, i)?,
                Node::Obj(id) => {
                    let Def::Expr(def) = c.def(id) else {
                        return None;
                    };
                    let list = entry(c, def);
                    bounds(&list.nodes, list.root as usize)?
                }
                Node::Bin(Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow, ..) => continue,
                _ => return None,
            };
            let span = (b - a).abs();
            if span >= MAX_NODES as f64 {
                return None;
            }
            let n = span as usize + 1;
            if length.replace(n).is_some_and(|prev| prev != n) {
                return None;
            }
        }
    }
    let n = length?;
    (size * n <= MAX_NODES && work * n as u64 <= parse::MAX_COST).then_some(n)
}

/// A named list contributes an actual dependent number to each function.
/// An arithmetic operation between numeric operands of a list also gives
/// a number, so its value (and not its construction) prints in the formula.
fn coefficient(c: &mut Construction, nodes: [Node; 3]) -> Result<Node, String> {
    let scalar = reparse(
        c,
        Kind::Number,
        &nodes,
        &[Lit::Plain, Lit::Plain, Lit::Plain],
        2,
    )
    .ok_or("invalid list coefficient")?;
    let name = format!("\0coefficient{}", c.len());
    add(c, &name, scalar, Kind::Number).map(Node::Obj)
}

fn row(c: &mut Construction, tree: &Parsed, k: usize) -> Result<Parsed, String> {
    if !reserve_work(tree.nodes.len() as u64) {
        return Err("the expression is too large to evaluate".into());
    }
    let mut nodes = tree.nodes.clone();
    let mut lits = tree.lits.clone();
    for i in 0..nodes.len() {
        if tree.tys[i] != Ty::List(Elem::Num) {
            continue;
        }
        nodes[i] = match nodes[i] {
            Node::Range(..) => {
                let (a, b) = bounds(&tree.nodes, i).ok_or("expected a fixed range")?;
                Node::Num(if a <= b { a + k as f64 } else { a - k as f64 })
            }
            Node::Obj(id) => coefficient(
                c,
                [
                    Node::Obj(id),
                    Node::Num((k + 1) as f64),
                    Node::ListOp(ListOp::Element(None), 0, 1),
                ],
            )?,
            Node::Bin(op, a, b) => {
                let (left, right) = (nodes[a as usize], nodes[b as usize]);
                let scalar = |n: Node| matches!(n, Node::Num(_) | Node::Obj(_));
                if !scalar(left) || !scalar(right) {
                    continue;
                }
                coefficient(c, [left, right, Node::Bin(op, 0, 1)])?
            }
            _ => return Err("expected arithmetic on numeric ranges".into()),
        };
        lits[i] = Lit::Plain;
    }
    reparse(c, Kind::Function, &nodes, &lits, tree.root)
        .ok_or_else(|| "cannot expand the function list".into())
}

pub(super) fn functions(c: &mut Construction, name: &str, tree: &Parsed) -> Result<Id, String> {
    let n = length(c, &[tree]).ok_or("a function cannot give a list")?;
    let checkpoint = c.checkpoint();
    let result = (|| {
        let mut ids = Vec::with_capacity(n);
        for k in 0..n {
            let parsed = row(c, tree, k)?;
            let label = format!("\0function{}", c.len());
            ids.push(if tree.uses_y {
                two_variable_function(c, &label, parsed)?
            } else {
                function(c, &label, parsed, false)?
            });
        }
        super::list_of_functions(c, name, ids)
    })();
    if result.is_err() {
        c.discard_since(checkpoint);
    }
    result
}

/// A Cartesian product of the ranges would add spurious curves. Use the
/// same list position in both coordinates and keep the parameter free.
pub(crate) fn curves(
    c: &mut Construction,
    name: &str,
    parameter: &str,
    x: &str,
    y: &str,
) -> Option<Result<Id, String>> {
    let x = parse::parse_variable(c, x, parameter).ok()?;
    let y = parse::parse_variable(c, y, parameter).ok()?;
    if !(x.uses_var || y.uses_var)
        || ![&x, &y]
            .iter()
            .any(|tree| tree.tys[tree.root as usize] == Ty::List(Elem::Num))
    {
        return None;
    }
    let n = length(c, &[&x, &y])?;
    let checkpoint = c.checkpoint();
    let result = (|| {
        let packed = |id: Id| u32::try_from(id.0).map_err(|_| "too many objects".to_owned());
        let mut bound = |v| {
            let label = format!("\0arg{}", c.len());
            packed(c.add(&label, Def::Number(v)).map_err(|e| e.to_string())?)
        };
        let bounds = [bound(-10.0)?, bound(10.0)?];
        let mut ids = Vec::with_capacity(n);
        for k in 0..n {
            let mut coordinate = |tree: &Parsed| {
                let parsed = row(c, tree, k)?;
                let label = format!("\0curveCoordinate{}", c.len());
                let id = numeric_function(c, &label, parsed)?;
                set_function_parameter_name(c, id, parameter);
                packed(id)
            };
            let coordinates = [coordinate(&x)?, coordinate(&y)?];
            let label = format!("\0curve{}", c.len());
            ids.push(
                c.add(
                    &label,
                    Def::Measure(MeasureDef::CartesianCurve {
                        coordinates,
                        bounds,
                    }),
                )
                .map_err(|e| e.to_string())?,
            );
        }
        list_of_objects(c, name, ids)
    })();
    if result.is_err() {
        c.discard_since(checkpoint);
    }
    Some(result)
}
