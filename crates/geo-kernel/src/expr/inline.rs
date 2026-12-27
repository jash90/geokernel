//! Inputs written in the place of an argument, which have no label: whether
//! two of them print other definitions, and whether one is a constant.

use super::fraction::{FreeFraction, Shape};
use super::{entry, free_decimal, free_fraction, map_children, CallOp, Entry, ExprDef, IfMode};
use super::{ListOp, Node};
use crate::algo::conic::ConicDef;
use crate::kernel::{angle::AngleStyle, Construction, Def, Id, Kind};

/// The most nodes a comparison looks at.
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

/// Whether the inputs `a` and `b` print definitions that are certainly not the
/// same. Labels and local variables are the only names in them, so objects
/// without a label are compared by what defines them, as a command object or
/// as a node of an expression.
///
/// In doubt they do not differ. That is so where the construction keeps more
/// beside a command than its inputs (the expression of a `Sequence` of points,
/// the run of a tool, the branch of an intersection), and where it has one
/// form for two spellings. A number that is a part of one definition and an
/// input of the other one is compared by its value.
pub(crate) fn differ(c: &Construction, a: Id, b: Id) -> bool {
    let mut pending = vec![(term(c, a), term(c, b))];
    for _ in 0..MAX_COMPARED {
        let Some(pair) = pending.pop() else {
            return false;
        };
        let differ = match pair {
            (Term::Object(a), Term::Object(b)) => a != b,
            (Term::Rule(a, x), Term::Rule(b, y)) => {
                other_literal(c, x, y) || other_rule(c, a, b, &mut pending)
            }
            (Term::Node(a, i), Term::Node(b, j)) => other_node(c, (a, i), (b, j), &mut pending),
            (Term::Rule(rule, _), Term::Node(d, i)) | (Term::Node(d, i), Term::Rule(rule, _)) => {
                let node = &entry(c, d).nodes[i as usize];
                let literal = super::children(node).next().is_none();
                // One command can be an object here and a node there, and a
                // literal too. No operation is an object without a label.
                is_command(node) == rule.is_free() || !is_command(node) && !literal
            }
            (Term::Object(_), _) | (_, Term::Object(_)) => true,
        };
        if differ {
            return true;
        }
    }
    false
}

/// A free number holds its value alone; how it was written is kept beside it.
fn other_literal(c: &Construction, a: Option<Id>, b: Option<Id>) -> bool {
    a.zip(b).is_some_and(|(a, b)| {
        free_decimal(c, a) != free_decimal(c, b) || free_fraction(c, a) != free_fraction(c, b)
    })
}

/// Whether two definitions are certainly other commands. The inputs of one
/// command are left to compare.
fn other_rule(c: &Construction, a: Def, b: Def, pending: &mut Vec<(Term, Term)>) -> bool {
    if a.is_free() || b.is_free() {
        return a != b;
    }
    if let (Def::Equation(a), Def::Equation(b)) = (a, b) {
        let tree = |index| {
            let d = ExprDef {
                kind: Kind::Number,
                angle_style: AngleStyle::Unbounded,
                allows_infinite_point: false,
                index,
            };
            node_term(c, d, entry(c, d).root)
        };
        let (old, new) = (super::equation::trees(c, a), super::equation::trees(c, b));
        pending.extend(old.iter().zip(&new).map(|(&a, &b)| (tree(a), tree(b))));
        return a.is_conic() != b.is_conic();
    }
    let pair = |(&a, &b): (&Id, &Id)| (term(c, a), term(c, b));
    if let (Some(old), Some(new)) = (conic_pair(a), conic_pair(b)) {
        // Which form it is and in which order depends on the other points of
        // the two that there are when it is made.
        if old != [new[1], new[0]] {
            pending.extend(old.iter().zip(&new).map(pair));
        }
        return false;
    }
    if let (Some(old), Some(new)) = (a.list(), b.list()) {
        let (old, new) = (c.list(old), c.list(new));
        if old.len() != new.len() {
            return true;
        }
        pending.extend(old.iter().zip(new).map(pair));
    }
    let [old, new] = [a, b].map(|def| arguments(c, def));
    pending.extend(old.0.iter().zip(&new.0).map(pair));
    old.0.len() != new.0.len() || old.1 != new.1 || command_name(&a) != command_name(&b)
}

/// The inputs of a command, and the numbers among its arguments in their order,
/// with `None` in the place of an input. `+1` is an object where `1` is a part
/// of the definition, but it counts as a number too.
fn arguments(c: &Construction, def: Def) -> (Vec<Id>, Vec<Option<u64>>) {
    let text = match def {
        Def::Conic(ConicDef::LiteralRadius { radius, .. }) => format!("Literal({radius:?})"),
        Def::CircleRadius { radius, .. } => format!("Object({radius:?})"),
        _ => format!("{def:?}"),
    };
    let written = |id: Id| {
        let leaf = |f: FreeFraction| matches!(f.shape, Shape::Leaf { .. });
        c.is_inline(id) && free_fraction(c, id).is_some_and(leaf)
    };
    // Zero has no sign in a printed definition.
    let bits = |number: f64| (number + 0.0).to_bits();
    let first = |text: &str| text.split(')').next().map(str::to_owned);
    let mut inputs = def.parents().as_slice().to_vec();
    let mut numbers = Vec::new();
    for (i, part) in text.split("Literal(").enumerate() {
        if i > 0 {
            numbers.push(first(part).and_then(|n| n.parse().ok()).map(bits));
        }
        for object in part.split("Object(Id(").skip(1) {
            let id = first(object).and_then(|n| n.parse().ok()).map(Id);
            let id = id.filter(|&id| written(id));
            inputs.retain(|&input| Some(input) != id);
            numbers.push(id.and_then(|id| c.number(id)).map(bits));
        }
    }
    (inputs, numbers)
}

/// The two conics of an intersection of them.
fn conic_pair(def: Def) -> Option<[Id; 2]> {
    match def {
        Def::IntersectCircles { c1, c2, .. } => Some([c1, c2]),
        Def::IntersectConics(pair) => Some([pair.first, pair.second]),
        _ => None,
    }
}

/// The names of the variants around the first input in the debug form, which
/// tell the commands of a group apart. Later fields can be a state that is
/// not printed, but those of an integral say which command it is.
fn command_name(def: &Def) -> String {
    match *def {
        Def::Calculus(_) => return letters(def),
        Def::CircleRadius { center, .. } => {
            let radius = 0.0;
            return command_name(&Def::Conic(ConicDef::LiteralRadius { center, radius }));
        }
        _ => {}
    }
    let mut text = format!("{def:?}");
    let digit = text.find(|c: char| c.is_ascii_digit());
    let ends = [digit, text.find("Literal("), text.find("Object(")];
    text.truncate(ends.into_iter().flatten().min().unwrap_or(text.len()));
    text
}

fn letters(form: &impl std::fmt::Debug) -> String {
    let mut text = format!("{form:?}");
    text.retain(|c| !c.is_ascii_digit());
    text
}

fn other_node(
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
        // The numbers in a command can be places in tables of the kernel.
        (x, y) if is_command(&x) => letters(&x) == letters(&y),
        (x, y) => x == y,
    };
    if !same
        || e.lits[i as usize] != f.lits[j as usize]
        || a.angle_style != b.angle_style
        || e.function_of_y != f.function_of_y
        || e.variable != f.variable
        || e.curve_parameter != f.curve_parameter
    {
        return true;
    }
    let children = |e: &Entry, i: u32| super::children(&e.nodes[i as usize]).collect::<Vec<_>>();
    let (left, right) = (children(e, i), children(f, j));
    let pairs = left.iter().zip(&right);
    pending.extend(pairs.map(|(&i, &j)| (node_term(c, a, i), node_term(c, b, j))));
    left.len() != right.len()
}

/// Whether the tree of `d` reads no object and holds no command: the
/// reference makes an independent object of it, while the output of a command
/// depends on its algorithm (`Inspecting.isDynamicGeoElement`).
///
/// `Dot`, `Cross`, `BinomialCoefficient` and `nPr` count as constants: they are
/// operations in the reference as well (`saved-chart-parts-023`).
pub(crate) fn is_constant(c: &Construction, d: ExprDef) -> bool {
    let entry = entry(c, d);
    entry.parents.is_empty() && !entry.nodes.iter().any(is_command)
}

pub(super) fn is_command(node: &Node) -> bool {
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
        | Node::SystemFunction(..)
        | Node::BetaIncomplete { .. }
        | Node::FnName(_) => false,
        // These read an object, so their tree is no constant anyway.
        Node::Obj(_)
        | Node::ItemObject(_)
        | Node::FunctionObject(_)
        | Node::Apply(..)
        | Node::Apply2(..)
        | Node::ApplyN(..)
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
