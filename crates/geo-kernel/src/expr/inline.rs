//! Inputs written in the place of an argument, which have no label: whether
//! two of them print one definition, and whether one is a constant.

use super::{entry, free_decimal, free_fraction, map_children, CallOp, Entry, ExprDef, IfMode};
use super::{ListOp, Node};
use crate::algo::calculus::CalculusDef;
use crate::kernel::{Construction, Def, Id};

/// The most nodes a comparison looks at. Inputs beyond it count as different.
const MAX_COMPARED: u64 = super::parse::MAX_COST;

/// What stands in one place of a printed definition.
#[derive(Clone, Copy)]
enum Term {
    /// A labelled object, which prints as its label.
    Object(Id),
    /// A command, of an object without a label or inside an expression.
    Rule(Def, Option<Id>),
    /// Any other node of an expression.
    Node(ExprDef, u32),
}

fn term(c: &Construction, mut id: Id) -> Term {
    loop {
        let Def::Expr(d) = c.def(id) else {
            return if c.is_inline(id) {
                Term::Rule(c.def(id), Some(id))
            } else {
                Term::Object(id)
            };
        };
        if !c.is_inline(id) {
            return Term::Object(id);
        }
        match named(entry(c, d), entry(c, d).root) {
            Ok(inner) => id = inner,
            Err(i) => return node_term(c, d, i),
        }
    }
}

/// The object the node `i` stands for, or the node behind the items of a list.
fn named(e: &Entry, mut i: u32) -> Result<Id, u32> {
    loop {
        match e.nodes[i as usize] {
            Node::Item(inner) => i = inner,
            Node::Obj(id) | Node::ItemObject(id) | Node::FunctionObject(id) => return Ok(id),
            _ => return Err(i),
        }
    }
}

fn node_term(c: &Construction, d: ExprDef, i: u32) -> Term {
    match named(entry(c, d), i) {
        Ok(id) => term(c, id),
        Err(i) => match entry(c, d).nodes[i as usize] {
            Node::Cmd(def, _) => Term::Rule(def, None),
            _ => Term::Node(d, i),
        },
    }
}

/// Whether the inputs `a` and `b` print one definition. Labels are the only
/// names in it, so objects without one are compared by what defines them, as
/// a command object or as a node of an expression. A command object whose own
/// inputs have no label is only known for the definite integral, the distance
/// and the midpoint: any other counts as different here.
pub(crate) fn same_input(c: &Construction, a: Id, b: Id) -> bool {
    let mut pending = vec![(term(c, a), term(c, b))];
    for _ in 0..MAX_COMPARED {
        let Some(pair) = pending.pop() else {
            return true;
        };
        let same = match pair {
            (Term::Object(a), Term::Object(b)) => a == b,
            (Term::Rule(a, x), Term::Rule(b, y)) => {
                same_literal(c, x, y) && same_rule(c, a, b, &mut pending)
            }
            (Term::Node(a, i), Term::Node(b, j)) => same_node(c, (a, i), (b, j), &mut pending),
            _ => false,
        };
        if !same {
            return false;
        }
    }
    false
}

/// Whether two arguments are one expression, however their operations are
/// written.
pub(crate) fn same_source(c: &Construction, a: &str, b: &str) -> bool {
    let parse = |source| super::parse::parse_argument(c, source);
    let (Ok(a), Ok(b)) = (parse(a), parse(b)) else {
        return false;
    };
    a.root == b.root && a.nodes == b.nodes && a.lits == b.lits
}

/// A free number holds its value alone; how it was written is kept beside it.
fn same_literal(c: &Construction, a: Option<Id>, b: Option<Id>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            free_decimal(c, a) == free_decimal(c, b) && free_fraction(c, a) == free_fraction(c, b)
        }
        _ => true,
    }
}

fn same_rule(c: &Construction, a: Def, b: Def, pending: &mut Vec<(Term, Term)>) -> bool {
    match (a, b) {
        (Def::Distance(p, q), Def::Distance(r, s)) | (Def::Midpoint(p, q), Def::Midpoint(r, s)) => {
            pending.extend([(term(c, p), term(c, r)), (term(c, q), term(c, s))]);
            true
        }
        (Def::Calculus(a), Def::Calculus(b)) => match (integral(a), integral(b)) {
            (Some((command, old)), Some((other, new))) => {
                let id = |id: u32| term(c, Id(id as usize));
                let same = command == other && old.len() == new.len();
                pending.extend(old.into_iter().zip(new).map(|(a, b)| (id(a), id(b))));
                same
            }
            _ => a == b,
        },
        // The construction keeps what these are made of beside them.
        (Def::PenStroke | Def::Turtle | Def::Walk(_) | Def::Image(_), _) => false,
        _ => a == b,
    }
}

/// The inputs of a definite integral, with what else tells its commands
/// apart: whether it is between two functions, and the numeric one.
fn integral(def: CalculusDef) -> Option<([bool; 2], Vec<u32>)> {
    let (command, inputs, evaluate) = match def {
        CalculusDef::DefiniteIntegral {
            function,
            a,
            b,
            evaluate,
            numeric,
        } => ([false, numeric], vec![function, a, b], evaluate),
        CalculusDef::IntegralFunctions {
            f,
            g,
            a,
            b,
            evaluate,
        } => ([true, false], vec![f, g, a, b], evaluate),
        _ => return None,
    };
    Some((command, inputs.into_iter().chain(evaluate).collect()))
}

fn same_node(
    c: &Construction,
    (a, i): (ExprDef, u32),
    (b, j): (ExprDef, u32),
    pending: &mut Vec<(Term, Term)>,
) -> bool {
    let (e, f) = (entry(c, a), entry(c, b));
    let bare = |e: &Entry, i: u32| {
        let mut node = e.nodes[i as usize];
        map_children(&mut node, |_| 0);
        node
    };
    let same = match (bare(e, i), bare(f, j)) {
        // Both undefined literals print as '?' in the definition.
        (Node::Num(x), Node::Num(y)) if x.is_nan() && y.is_nan() => true,
        (x, y) => x == y,
    };
    if !same
        || e.lits[i as usize] != f.lits[j as usize]
        || a.angle_style != b.angle_style
        || e.function_of_y != f.function_of_y
        || e.variable != f.variable
    {
        return false;
    }
    let children = |e: &Entry, i: u32| super::children(&e.nodes[i as usize]).collect::<Vec<_>>();
    let (left, right) = (children(e, i), children(f, j));
    let pairs = left.iter().zip(&right);
    pending.extend(pairs.map(|(&i, &j)| (node_term(c, a, i), node_term(c, b, j))));
    left.len() == right.len()
}

/// Whether the tree of `d` reads no object and holds no command: the
/// reference makes an independent object of it, while the output of a command
/// depends on its algorithm (`Inspecting.isDynamicGeoElement`).
///
/// `Dot`, `Cross` and `BinomialCoefficient` have no nodes of their own: they
/// are operations in the reference as well (`saved-chart-parts-023`).
pub(crate) fn is_constant(c: &Construction, d: ExprDef) -> bool {
    let entry = entry(c, d);
    entry.parents.is_empty() && !entry.nodes.iter().any(is_command)
}

fn is_command(node: &Node) -> bool {
    match *node {
        Node::Num(_)
        | Node::MinusOne
        | Node::Degree
        | Node::AngleLiteral(_)
        | Node::Imaginary
        | Node::Bool(_)
        | Node::Text
        | Node::Var
        | Node::VarY
        | Node::CasVariable(_)
        | Node::Local(..)
        | Node::Tuple(..)
        | Node::Polar(..)
        | Node::List(..)
        | Node::Item(_)
        | Node::BetaIncomplete { .. }
        | Node::FnName(_) => false,
        // These read an object, so their tree is no constant anyway.
        Node::Obj(_)
        | Node::ItemObject(_)
        | Node::FunctionObject(_)
        | Node::Apply(..)
        | Node::Apply2(..)
        | Node::Side(..)
        | Node::CellItem(_)
        | Node::CellWatch(_) => false,
        // `Length` of a point or a vector; all others are functions.
        Node::Un(op, _) => op == super::Un::Length,
        // `Sum` and `Product` over `x` count their terms.
        Node::Bin(op, ..) => op.is_command() || op == super::Bin::FoldCount,
        // The other modes are the operations of a function in `x`.
        Node::If(mode, ..) => matches!(mode, IfMode::Algo | IfMode::AlgoNext),
        // `l(n)` and `l(i, x)` are operations, and the last two are parts of
        // a `Zip`.
        Node::ListOp(op, ..) => !matches!(op, ListOp::Index | ListOp::ObjectIndex(_)),
        Node::Call(op, ..) => {
            !matches!(op, CallOp::ElementOf | CallOp::Lambda | CallOp::LocalApply)
        }
        Node::Cmd(..)
        | Node::Vector(_)
        | Node::Algebra(..)
        | Node::Cas(..)
        | Node::TextCmd(..)
        | Node::Financial(..)
        | Node::Probability(..)
        | Node::Random(..)
        | Node::RandomList(..)
        | Node::Relation { .. }
        | Node::Base { .. }
        | Node::Extremum(..)
        | Node::RootList(_)
        | Node::InequalityVertices(_)
        | Node::FunctionAsymptotes(_)
        | Node::VertexForm(_)
        | Node::Iteration { .. }
        | Node::PolynomialPart(..)
        | Node::SystemFunction(..)
        | Node::Inverse(_)
        | Node::Dilate(..)
        | Node::Transform(..)
        | Node::CellRange(..)
        | Node::CellLookup(..)
        | Node::Range(..)
        | Node::Seq(..)
        | Node::Filter { .. }
        | Node::Defined(..)
        | Node::ObjectDefined(_)
        | Node::IntervalBound(..) => true,
    }
}
