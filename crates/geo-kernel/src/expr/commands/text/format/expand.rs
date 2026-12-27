//! The expanded tree of a function that calls other functions.
//!
//! `AlgoDependentFunction` expands every call of a function into the
//! callee's expression, the argument in place of its variable, and keeps
//! that tree. Text can build it on demand. A dependent one-variable
//! function with full multivariable calls also keeps a bounded expansion
//! for symbolic readers, which need the actual argument substitutions.

use crate::algo::calculus::CalculusDef;
use crate::expr::{
    children, evaluatable, map_children, types, Bin, Entry, Lit, Node, Parsed, MAX_DEPTH,
};
use crate::kernel::{Construction, Def, Id, Kind};

/// The largest expanded tree that is printed; a larger one shows the
/// definition instead. Nested calls double the tree at every level.
const MAX_EXPANDED_NODES: usize = 1 << 16;

/// Whether the function `f` keeps its tree secret: its call stays a call,
/// which the text shows as the command.
pub(super) fn is_secret(c: &Construction, f: Id) -> bool {
    matches!(c.def(f), Def::Calculus(d) if d.keeps_tree_secret())
}

/// Whether the function `f` is a freehand function, whose call shows its
/// operation.
pub(super) fn is_freehand(c: &Construction, f: Id) -> bool {
    matches!(c.def(f), Def::Calculus(CalculusDef::Freehand { .. }))
}

/// Whether the function `f` is a data function, whose call shows its
/// operation.
pub(super) fn is_data(c: &Construction, f: Id) -> bool {
    matches!(
        c.def(f),
        Def::Calculus(CalculusDef::Data { .. } | CalculusDef::EmptyData)
    )
}

/// Whether the text of the function's tree differs from its definition:
/// it calls a function that has a tree of its own, or one that keeps it
/// secret, or a line or a freehand function.
pub(super) fn calls_functions(c: &Construction, e: &Entry) -> bool {
    // AlgoDependentFunction expands a conditional as a whole. If one
    // called function has no value, keep the other calls by name too.
    if matches!(e.nodes[e.root as usize], Node::If(..))
        && e.nodes.iter().any(|node| {
            matches!(*node, Node::Apply(id, _) | Node::Apply2(id, ..) | Node::ApplyN(id, ..)
                if !c.value(id).is_defined())
        })
    {
        return false;
    }
    e.nodes.iter().any(|node| match *node {
        Node::Apply2(f, ..) | Node::ApplyN(f, ..) => {
            crate::expr::function_object_entry(c, f).is_some()
        }
        Node::Apply(f, _) => {
            is_secret(c, f)
                || evaluatable::is_evaluatable(c.kind(f))
                || is_freehand(c, f)
                || is_data(c, f)
                || crate::expr::function_object_entry(c, f).is_some()
        }
        _ => false,
    })
}

/// The tree of the function `e` with every call of a function that has a
/// tree replaced by that tree, the argument in place of its variable. A
/// call of a function without a shown tree stays a call. `None` when the
/// tree would be too large.
pub(crate) fn expanded(c: &Construction, e: &Entry) -> Option<Entry> {
    expanded_at(c, e, e.root)
}

pub(super) fn expanded_at(c: &Construction, e: &Entry, node: u32) -> Option<Entry> {
    expand(c, e, node, None)
}

/// Use the same node allowance as the equation builder. Charge visits
/// before descending, including substitutions that add no new node.
pub(crate) fn expanded_body(c: &Construction, e: &Entry) -> Option<Entry> {
    let limit = crate::expr::equation::MAX_FUNCTION_NODES;
    let mut result = expand(c, e, e.root, Some(limit))?;
    result.interval = e.interval;
    result.grows = true;
    Some(result)
}

fn expand(c: &Construction, e: &Entry, node: u32, remaining: Option<usize>) -> Option<Entry> {
    let mut copier = Copier {
        c,
        remaining,
        nodes: Vec::new(),
        lits: Vec::new(),
    };
    let root = copier.copy(e, node, Subst::default(), 0)?;
    let (tys, depth, cost, vars) = types::check(c, &copier.nodes, root).ok()?;
    let at = |v: &[u64]| v[root as usize];
    // One substituted argument may be referenced many times. A small
    // arena can therefore still give a very large walk for a derivative.
    if remaining.is_some_and(|limit| depth[root as usize] > MAX_DEPTH || at(&cost) > limit as u64) {
        return None;
    }
    let mut expanded = Entry::new(
        c,
        Parsed {
            nodes: copier.nodes,
            lits: copier.lits,
            tys,
            root,
            parents: e.parents.clone(),
            inputs: e.inputs.clone(),
            uses_var: false,
            uses_y: false,
            depth: depth[root as usize],
            cost: at(&cost),
            vars: at(&vars),
        },
        true,
    );
    expanded.function_of_y = e.function_of_y;
    expanded.curve_parameter = e.curve_parameter.clone();
    expanded.take_variable(c, e);
    Some(expanded)
}

/// What the variables of a copied function stand for: the argument of a
/// function of one variable, or the arguments of one of several.
#[derive(Clone, Copy, Default)]
struct Subst<'a> {
    x: Option<u32>,
    y: Option<u32>,
    /// The parameters of a function of several variables, in declaration order.
    locals: &'a [u32],
}

struct Copier<'a> {
    c: &'a Construction,
    remaining: Option<usize>,
    nodes: Vec<Node>,
    lits: Vec<Lit>,
}

impl Copier<'_> {
    /// Copies the subtree `i` of `source` into the new arena, `argument`
    /// in place of the variable of `source`; where it is.
    fn copy(&mut self, source: &Entry, i: u32, argument: Subst<'_>, depth: u32) -> Option<u32> {
        if depth > MAX_DEPTH || self.nodes.len() >= MAX_EXPANDED_NODES {
            return None;
        }
        if let Some(left) = &mut self.remaining {
            *left = left.checked_sub(1)?;
            if !crate::expr::reserve_work(1) {
                return None;
            }
        }
        let node = source.nodes[i as usize];
        match (node, argument) {
            (Node::Var, Subst { x: Some(x), .. }) => return Some(x),
            (Node::VarY, Subst { y: Some(y), .. }) => return Some(y),
            (Node::Local(k, _), Subst { locals, .. }) if (k as usize) < locals.len() => {
                return Some(locals[k as usize]);
            }
            _ => {}
        }
        let lit = || source.lits[i as usize].clone();
        if let Node::ApplyN(f, first, len) = node {
            if let Some(callee) = crate::expr::function_object_entry(self.c, f) {
                if let Node::SystemFunction(n, body) = callee.nodes[callee.root as usize] {
                    if u32::from(n) != len || !(3..=17).contains(&len) {
                        return None;
                    }
                    // Arguments in ApplyN are Item references. Substitute
                    // the underlying roots so precedence is preserved.
                    let mut locals = Vec::with_capacity(len as usize);
                    for i in first..first + len {
                        let Node::Item(j) = source.nodes[i as usize] else {
                            return None;
                        };
                        locals.push(self.copy(source, j, argument, depth + 1)?);
                    }
                    let inner = Subst {
                        x: Some(locals[0]),
                        y: Some(locals[1]),
                        locals: &locals,
                    };
                    return self.copy(callee, body, inner, depth + 1);
                }
            }
        }
        // a function of two variables: its body, the arguments in place of
        // its parameters
        if let Node::Apply2(f, a, b) = node {
            let a = self.copy(source, a, argument, depth + 1)?;
            let b = self.copy(source, b, argument, depth + 1)?;
            let callee = crate::expr::function_object_entry(self.c, f).filter(|callee| {
                matches!(
                    callee.nodes[callee.root as usize],
                    Node::SystemFunction(2, _)
                )
            });
            return match callee {
                Some(callee) => {
                    let Node::SystemFunction(_, body) = callee.nodes[callee.root as usize] else {
                        unreachable!("matched above")
                    };
                    let inner = Subst {
                        x: Some(a),
                        y: Some(b),
                        locals: &[a, b],
                    };
                    self.copy(callee, body, inner, depth + 1)
                }
                None => self.push(Node::Apply2(f, a, b), lit()),
            };
        }
        if let Node::Apply(f, a) = node {
            let argument = self.copy(source, a, argument, depth + 1)?;
            let callee = if is_secret(self.c, f) {
                None
            } else {
                crate::expr::function_object_entry(self.c, f)
            };
            let inner = Subst {
                x: Some(argument),
                ..Subst::default()
            };
            return match callee {
                Some(callee) => self.copy(callee, callee.root, inner, depth + 1),
                None => match (evaluatable::typed_body(self.c, f), self.c.raw_carrier(f)) {
                    (Some(body), _) => self.copy(body, body.root, inner, depth + 1),
                    (None, Some((a, b, c))) if b != 0.0 => self.line(a, b, c, argument, depth != 0),
                    (None, None) if self.c.kind(f) == Kind::Conic => {
                        Some(evaluatable::tree(self.c, f, argument, |node| {
                            self.nodes.push(node);
                            self.lits.push(Lit::default());
                            self.nodes.len() as u32 - 1
                        }))
                    }
                    _ => self.push(Node::Apply(f, argument), lit()),
                },
            };
        }
        // the items of a list, a call or a text command are contiguous
        let run = match node {
            Node::List(first, len)
            | Node::CellRange(first, len, _)
            | Node::TextCmd(_, first, len)
            | Node::ApplyN(_, first, len)
            | Node::Call(_, first, len) => Some((first, len)),
            _ => None,
        };
        if let Some((first, len)) = run {
            let start = self.copy_run(source, first, len, argument, depth)?;
            return self.push(
                match node {
                    Node::List(..) => Node::List(start, len),
                    Node::CellRange(_, _, template) => Node::CellRange(start, len, template),
                    Node::TextCmd(op, _, _) => Node::TextCmd(op, start, len),
                    Node::ApplyN(id, _, _) => Node::ApplyN(id, start, len),
                    Node::Call(op, _, _) => Node::Call(op, start, len),
                    _ => unreachable!("matched above"),
                },
                lit(),
            );
        }
        let old: Vec<u32> = children(&node).collect();
        let copied = old
            .iter()
            .map(|&child| self.copy(source, child, argument, depth + 1))
            .collect::<Option<Vec<_>>>()?;
        let mut copy = node;
        map_children(&mut copy, |child| {
            copied[old.iter().position(|&old| old == child).expect("a child")]
        });
        self.push(copy, lit())
    }

    /// The line `ax + by + c = 0` as a function of `argument`
    /// (`GeoLine.createLinearFunction`).
    fn line(&mut self, a: f64, b: f64, c: f64, argument: u32, keep_zero: bool) -> Option<u32> {
        // adding zero turns a negative zero into zero
        let slope = self.push(Node::Num(-a / b + 0.0), Lit::LineSlope { keep_zero })?;
        let linear = self.push(Node::Bin(Bin::Mul, slope, argument), Lit::default())?;
        let constant = -c / b;
        if constant == 0.0 {
            return Some(linear);
        }
        let constant = self.push(Node::Num(constant), Lit::default())?;
        self.push(Node::Bin(Bin::Add, linear, constant), Lit::default())
    }

    /// Copy the children before appending the run itself. An argument
    /// can expand to several nodes. The evaluator indexes the argument
    /// roots by offset, so they must still be contiguous.
    fn copy_run(
        &mut self,
        source: &Entry,
        first: u32,
        len: u32,
        argument: Subst<'_>,
        depth: u32,
    ) -> Option<u32> {
        if len as usize > MAX_EXPANDED_NODES.saturating_sub(self.nodes.len())
            || self.remaining.is_some_and(|left| (len as usize) > left)
        {
            return None;
        }
        let mut run = Vec::with_capacity(len as usize);
        for item in first..first + len {
            let at = self.nodes.len();
            let index = self.copy(source, item, argument, depth + 1)? as usize;
            if index >= at && index + 1 == self.nodes.len() {
                run.push((self.nodes.pop()?, self.lits.pop()?));
            } else {
                // A substituted argument may refer to an earlier node.
                run.push((self.nodes[index], self.lits[index].clone()));
            }
        }
        let start = self.nodes.len() as u32;
        for (node, lit) in run {
            self.push(node, lit)?;
        }
        Some(start)
    }

    /// Adds a node over its copied children.
    fn push(&mut self, node: Node, lit: Lit) -> Option<u32> {
        if self.nodes.len() >= MAX_EXPANDED_NODES {
            return None;
        }
        let index = self.nodes.len() as u32;
        self.nodes.push(node);
        self.lits.push(lit);
        Some(index)
    }
}

#[cfg(test)]
mod tests {
    use crate::Def;

    #[test]
    fn repeated_arguments_cannot_hide_a_large_expansion() {
        let mut call = "x".to_owned();
        for _ in 0..15 {
            call = format!("F({call},1,2)");
        }
        let c = crate::script::load(&format!("F(a,b,c) = a+a\nh(x) = {call}")).unwrap();
        let h = c.id("h").unwrap();
        let Def::Expr(d) = c.def(h) else {
            panic!("expected expression")
        };
        let e = crate::expr::source_entry(&c, d);
        assert!(e.expands_body);
        assert!(e.expanded_body.is_none());
        assert_eq!(c.function_value(h, 2.0), Some(65536.0));
    }
}
