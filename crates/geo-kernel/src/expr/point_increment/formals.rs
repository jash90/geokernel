//! Resolve variables in XML point steps before scalar evaluation.
//! A coordinate such as x(...) may be a product with a formal x.
//! The headings of Sum, Product and If depend on the input rows.

use super::super::{
    self as expr,
    eval::{Ctx, Env, Lists},
    parse, CallOp, Construction, Elem, Kind, ListOp, Lit, Node, Ty, Un, NONE,
};
use super::{calculus, possible_function};

const X: u8 = 1;
const Y: u8 = 2;
const Z: u8 = 4;
const T: u8 = 8;
const UNDEFINED: u8 = 16;
const MULTI: u8 = 32;

fn named_axes(c: &Construction, id: crate::Id) -> u8 {
    if c.kind(id) != Kind::FunctionNVar {
        return X;
    }
    let Some(expr::Variable::Named(names)) =
        expr::function_object_entry(c, id).and_then(|e| e.variable.as_ref())
    else {
        return X | Y | MULTI;
    };
    names.split(',').fold(MULTI, |axes, name| {
        axes | match name.trim() {
            "x" => X,
            "y" => Y,
            "z" => Z,
            "t" => T,
            _ => 0,
        }
    })
}

// A single-variable fold uses x, including for z and t.
// The y variable selects FunctionNvarFold, which accumulates
// headings until the first item that is not a function.
fn fold_axes(items: impl Iterator<Item = u8> + Clone) -> u8 {
    if !items.clone().any(|v| v & (Y | MULTI | UNDEFINED) != 0) {
        return X;
    }
    let mut mask = 0;
    for variables in items {
        if variables == 0 {
            return mask | UNDEFINED;
        }
        // GeoFunction.operationSymb borrows the other operand's
        // variables when one function is missing. This makes an
        // undefined function with a heading. The next operation can
        // combine that heading normally.
        let missing = |v: u8| v & !MULTI == UNDEFINED;
        let undefined = missing(variables) || missing(mask);
        mask = (mask | variables) & !UNDEFINED;
        if undefined {
            mask |= UNDEFINED;
        }
    }
    mask
}

// A single evaluation arena covers all selections in this step. Only
// allocate a typed snapshot when a heading requires the actual value.
struct Selection<'a> {
    c: &'a Construction,
    entry: Option<expr::Entry>,
    lists: Lists,
}

impl Selection<'_> {
    const LIMIT: &str = "the point increment exceeds the style evaluation budget";

    fn read<T>(
        &mut self,
        parsed: &parse::Parsed,
        read: impl FnOnce(Ctx<'_, true>) -> T,
    ) -> Result<T, String> {
        let entry = self
            .entry
            .get_or_insert_with(|| expr::Entry::new(self.c, parsed.clone(), false));
        let result = read(Ctx {
            lists: Some(&self.lists),
            meter: Some(&self.lists),
            ..Ctx::new(self.c, entry, &Env::None)
        });
        if self.lists.over() {
            return Err(Self::LIMIT.into());
        }
        Ok(result)
    }

    fn branch(&mut self, parsed: &parse::Parsed, i: usize) -> Result<Option<u32>, String> {
        self.read(parsed, |ctx| ctx.if_alternative(i as u32))
    }

    // A count limits the fold but not the selection of its class.
    // First/Take, by contrast, supply a shorter list.
    fn list_axes(&mut self, parsed: &parse::Parsed, list: u32) -> Result<u8, String> {
        let Some((start, len)) = self.read(parsed, |ctx| ctx.list(list))? else {
            return Ok(0);
        };
        if !self.lists.charge(u64::from(len)) {
            return Err(Self::LIMIT.into());
        }
        let variables = (0..len).map(|j| {
            let row = self.lists.read(self.c, start + j);
            match row.kind {
                Kind::Function => X,
                Kind::FunctionNVar => row
                    .object_id()
                    .map_or(X | Y | MULTI, |id| named_axes(self.c, id)),
                _ => 0,
            }
        });
        Ok(if variables.clone().any(|v| v != 0) {
            fold_axes(variables)
        } else if parsed.tys[list as usize] == Ty::List(Elem::Function) {
            X
        } else {
            0
        })
    }

    fn update(&mut self, parsed: &parse::Parsed, i: usize, node: Node) {
        // Evaluating a branch farther along the same parse must see
        // earlier rewrites of Defined, its operand and formal primes.
        if let Some(e) = &mut self.entry {
            e.nodes[i] = parsed.nodes[i];
            e.lits[i].clone_from(&parsed.lits[i]);
            if let Node::Defined(arg, _) = node {
                e.tys[arg as usize] = parsed.tys[arg as usize];
                e.lits[arg as usize].clone_from(&parsed.lits[arg as usize]);
            }
        }
    }
}

/// An XML step has no value for a formal x. A function-valued
/// expression becomes a literal NaN, but Length and the statistics
/// consuming a list of functions can still return live numbers.
/// Sum and Product instead choose their fold from the initial rows.
pub(in crate::expr) fn bind_formals(
    c: &Construction,
    parsed: &mut parse::Parsed,
    saved: &[(u32, Kind)],
) -> Result<(), String> {
    let products = parsed
        .lits
        .iter()
        .any(|lit| matches!(lit, Lit::StepProduct(..)));
    let coordinates = products || parsed.nodes.iter().any(|&node| {
        matches!(node, Node::Un(Un::X | Un::Y, arg) if possible_function(parsed.nodes[arg as usize]))
    });
    if !parsed.uses_var
        && !coordinates
        && !parsed.nodes.iter().any(|node| {
            matches!(
                node,
                Node::Var
                    | Node::ListOp(ListOp::Sum | ListOp::Product, ..)
                    | Node::Call(CallOp::StepDifferentiate { .. }, ..)
            )
        })
    {
        return Ok(());
    }
    // A coordinate can only bind a matching heading. Scalar
    // evaluation does not need these names after this pass.
    let mut formal = vec![0u8; parsed.nodes.len()];
    let product_slots = if products { parsed.nodes.len() } else { 0 };
    let mut free = vec![false; product_slots];
    // A coordinate interpreted as multiplication cannot supply
    // its own formal. The variable must occur in another operand
    // and survive any command that consumes a function.
    let mut inserted = vec![false; product_slots];
    let mut uses_heading = vec![false; parsed.nodes.len()];
    for (i, &node) in parsed.nodes.iter().enumerate().rev() {
        if let Node::Defined(arg, _) = node {
            // IsDefined observes which fold the selected list produced.
            uses_heading[arg as usize] = true;
        }
        if let Lit::StepProduct(_, left) = parsed.lits[i] {
            inserted[left as usize] = true;
            uses_heading[i] = true;
        }
        if let Node::Un(Un::X | Un::Y, arg) = node {
            if possible_function(parsed.nodes[arg as usize]) {
                uses_heading[arg as usize] = true;
            }
        }
        if uses_heading[i] {
            for arg in expr::children(&node).filter(|&j| j != NONE) {
                uses_heading[arg as usize] = true;
            }
        }
    }
    let mut selection = Selection {
        c,
        entry: None,
        lists: Lists::new(Vec::new()),
    };
    for i in 0..parsed.nodes.len() {
        let node = parsed.nodes[i];
        let axes = |arg: u32| if arg == NONE { 0 } else { formal[arg as usize] };
        let depends = |arg: u32| axes(arg) != 0;
        let function_axes = |arg: u32, nodes: &[Node]| {
            if arg == NONE {
                0
            } else if let Node::FunctionObject(id) = nodes[arg as usize] {
                named_axes(c, id)
            } else if matches!(
                nodes[arg as usize],
                Node::ListOp(
                    ListOp::Element(Some(Kind::Function))
                        | ListOp::ObjectIndex(Some(Kind::Function)),
                    ..
                )
            ) {
                X
            } else {
                axes(arg)
            }
        };
        let mut heading = None;
        let function = match node {
            Node::Var => {
                heading = Some(match parsed.lits[i] {
                    Lit::FoldParameter("y") => Y,
                    Lit::FoldParameter("z") => Z,
                    Lit::FoldParameter("t") => T,
                    _ => X,
                });
                !products || !inserted[i]
            }
            Node::Call(CallOp::StepDerivative(order), first, 2) if depends(first + 1) => {
                if matches!(parsed.tys[i], Ty::Num(_)) {
                    parsed.nodes[i] = Node::Call(CallOp::StepFormalDerivative(order), first, 2);
                }
                true
            }
            Node::Call(CallOp::FunctionShape, ..) => {
                heading = Some(expr::children(&node).fold(X, |mask, child| mask | axes(child)));
                true
            }
            Node::Call(CallOp::StepIntegral { numeric }, first, len) => {
                if len >= 3 {
                    let n = calculus::integrand_count(
                        numeric,
                        len,
                        parsed.tys[(first + len - 1) as usize],
                    );
                    if (first + n..first + len).any(depends) {
                        return Err("an integral bound must be a number".into());
                    }
                }
                false
            }
            Node::Call(CallOp::StepDifferentiate { .. }, first, len) => {
                if parsed.tys[first as usize] != Ty::Function && !depends(first) {
                    return Err("a derivative needs a function".into());
                }
                if len == 3 && depends(first + 2) {
                    return Err("the order of a derivative must be a number".into());
                }
                false
            }
            Node::Iteration { initial, count, .. } => depends(initial) || depends(count),
            Node::Range(a, b, d) | Node::Seq(_, a, b, d, _)
                if depends(a) || depends(b) || depends(d) =>
            {
                return Err("the bounds of Sequence must be numbers".into());
            }
            Node::ListOp(_, _, index)
                if depends(index) && !matches!(parsed.tys[index as usize], Ty::List(_)) =>
            {
                return Err("the index must be a number".into());
            }
            Node::ListOp(ListOp::Length, ..) => false,
            Node::List(first, len) => {
                let variables = (first..first + len).map(|j| {
                    let Node::Item(arg) = parsed.nodes[j as usize] else {
                        return axes(j);
                    };
                    function_axes(arg, &parsed.nodes)
                });
                let prefix = variables.clone().take_while(|&v| v != 0).count() as u32;
                parsed.lits[i] = Lit::StepFunctionPrefix(prefix);
                if variables.clone().any(|v| v != 0) {
                    heading = Some(fold_axes(variables));
                    true
                } else {
                    false
                }
            }
            Node::ListOp(ListOp::Sum | ListOp::Product, list, count) => {
                let elem = parsed.tys[list as usize];
                if depends(list) {
                    true
                } else if uses_heading[i]
                    && matches!(elem, Ty::List(Elem::Any | Elem::Function))
                    && (count == NONE || matches!(parsed.tys[count as usize], Ty::Num(_)))
                    && !matches!(parsed.tys[i], Ty::Vec | Ty::Complex)
                {
                    let mask = selection.list_axes(parsed, list)?;
                    heading = Some(mask);
                    mask != 0
                } else {
                    elem == Ty::List(Elem::Function)
                }
            }
            Node::ListOp(
                ListOp::Mean
                | ListOp::Median
                | ListOp::Min
                | ListOp::Max
                | ListOp::Sd
                | ListOp::SampleSd
                | ListOp::Variance
                | ListOp::SampleVariance
                | ListOp::SigmaXX { .. }
                | ListOp::Q1
                | ListOp::Q3
                | ListOp::Mad,
                ..,
            ) => false,
            Node::If(_, _, yes, no)
                if matches!(parsed.tys[i], Ty::List(_)) && axes(yes) != axes(no) =>
            {
                // A list-valued If copies only the chosen rows. Its
                // condition must share the enclosing evaluation budget.
                let chosen = selection.branch(parsed, i)?;
                heading = chosen.map(axes);
                chosen.is_some_and(depends)
            }
            Node::If(_, condition, yes, no)
                if (coordinates || uses_heading[i]) && !matches!(parsed.tys[i], Ty::List(_)) =>
            {
                // AlgoIf copies a template, then sets it from the
                // selected alternative. A point cannot be promoted,
                // a number can. A multivariable template keeps all
                // headings when given a single-variable alternative.
                let branch_axes = |j: u32| {
                    if j != NONE
                        && matches!(
                            parsed.nodes[j as usize],
                            Node::Call(CallOp::FunctionShape, ..)
                        )
                    {
                        X
                    } else {
                        function_axes(j, &parsed.nodes)
                    }
                };
                let a = branch_axes(yes);
                let b = branch_axes(no);
                let mask = if depends(condition) {
                    // The condition is a function of its own variables.
                    // Choosing a single branch now would lose them.
                    axes(condition) | a | b
                } else if a == 0 && matches!(parsed.tys[yes as usize], Ty::Vec | Ty::Complex) {
                    0
                } else if a == 0 || b == 0 || a == b {
                    a | b
                } else if (b & !(UNDEFINED | MULTI)).count_ones() > 1 {
                    b
                } else {
                    let chosen = selection.branch(parsed, i)?;
                    if chosen == Some(yes) {
                        a
                    } else {
                        b
                    }
                };
                // A nested N-var fold supplies the template even when
                // the selected heading itself has only one variable.
                let nvar = [yes, no].into_iter().any(|j| {
                    j != NONE
                        && matches!(parsed.lits[j as usize], Lit::StepFold(_))
                        && axes(j) & (Y | UNDEFINED) != 0
                });
                heading = Some(if nvar && mask != 0 {
                    mask | MULTI
                } else {
                    mask
                });
                mask != 0
            }
            Node::Un(op @ (Un::X | Un::Y), arg)
                if possible_function(parsed.nodes[arg as usize]) =>
            {
                let needed = if op == Un::X { X } else { Y };
                if axes(arg) & needed != 0 {
                    true
                } else if (!depends(arg) || !matches!(parsed.nodes[arg as usize], Node::If(..)))
                    && (matches!(parsed.tys[arg as usize], Ty::Vec | Ty::Complex)
                        || expr::types::is_line(c, &parsed.nodes, arg))
                {
                    depends(arg)
                } else {
                    return Err("a coordinate needs a point, vector or line".into());
                }
            }
            Node::Defined(arg, _) => {
                let class = saved
                    .binary_search_by_key(&(i as u32), |&(j, _)| j)
                    .ok()
                    .map(|k| saved[k].1);
                let bound = class.map_or_else(
                    || depends(arg),
                    |kind| matches!(kind, Kind::Function | Kind::FunctionNVar),
                );
                let a = arg as usize;
                let nvar = class.map_or_else(
                    || formal[a] & (Y | UNDEFINED | MULTI) != 0,
                    |kind| kind == Kind::FunctionNVar,
                );
                match (&parsed.lits[a], parsed.nodes[a]) {
                    (Lit::StepFold(items), _) => {
                        let defined = !nvar
                            || (formal[a] & UNDEFINED == 0
                                && items.iter().all(|&j| function_axes(j, &parsed.nodes) != 0));
                        parsed.nodes[i] = Node::Bool(defined);
                        parsed.lits[i] = Lit::StepFoldClass(if nvar {
                            Kind::FunctionNVar
                        } else {
                            Kind::Function
                        });
                    }
                    (_, Node::If(..) | Node::ListOp(ListOp::Sum | ListOp::Product, _, NONE))
                        if formal[a] & UNDEFINED != 0
                            && (nvar || matches!(parsed.nodes[a], Node::If(..))) =>
                    {
                        parsed.nodes[i] = Node::Bool(false);
                        parsed.lits[i] = Lit::StepFoldClass(Kind::FunctionNVar);
                    }
                    (_, Node::Call(CallOp::FunctionShape, ..)) => {}
                    (_, Node::ListOp(ListOp::Sum | ListOp::Product, list, _))
                        if bound
                            && (formal[a] & (Y | UNDEFINED | MULTI) != 0
                                || class == Some(Kind::FunctionNVar)
                                || !(parsed.tys[list as usize] == Ty::List(Elem::Function)
                                    && matches!(parsed.nodes[list as usize], Node::Obj(_)))) =>
                    {
                        // This anonymous fold has no named Function
                        // slots. Defined checks how many rows it uses.
                        if nvar {
                            parsed.lits[a] = Lit::StepNVarFold;
                        }
                        parsed.tys[a] = Ty::Function;
                        parsed.nodes[i] = Node::Defined(arg, false);
                    }
                    _ => parsed.nodes[i] = Node::Defined(arg, bound),
                }
                false
            }
            _ => expr::children(&node).any(depends),
        };
        selection.update(parsed, i, node);
        if !function {
            continue;
        }
        let mut mask = heading.unwrap_or_else(|| {
            expr::children(&node)
                .fold(0, |mask, child| mask | axes(child))
                .max(X)
        });
        // The variables inside commands are local to the command.
        // They cannot on their own turn a sibling coordinate into a product.
        // Once any free variable is present the full expression supplies
        // its headings, e.g. x(n) + y + Sum({x,x}) can use x.
        if products {
            free[i] = match node {
                Node::Var => matches!(parsed.lits[i], Lit::FoldParameter(_)),
                Node::If(..) | Node::ListOp(..) => false,
                _ if matches!(parsed.lits[i], Lit::StepFold(_)) => false,
                _ => expr::children(&node).any(|j| j != NONE && free[j as usize]),
            };
        }
        if let Lit::StepFold(items) = &parsed.lits[i] {
            // CmdSum chooses the class from the whole list. FunctionFold
            // renames the variable to x. A function of y instead selects
            // FunctionNvarFold, which keeps its variables until the first
            // item that is not a function, when it becomes undefined.
            if items
                .iter()
                .any(|&item| matches!(parsed.tys[item as usize], Ty::Vec | Ty::Complex))
            {
                return Err("a fold cannot mix points with functions".into());
            }
            mask = fold_axes(items.iter().map(|&item| function_axes(item, &parsed.nodes)));
        }
        // An incomplete N-var fold can stand alone (NaN), but
        // arithmetic cannot bind a function with no variables at all.
        if matches!(node, Node::Bin(..) | Node::Call(CallOp::FunctionShape, ..))
            && !matches!(parsed.lits[i], Lit::StepFold(_) | Lit::StepFoldPart)
            && expr::children(&node).any(|arg| axes(arg) & !MULTI == UNDEFINED)
        {
            return Err("the function has no heading".into());
        }
        formal[i] = mask;
    }
    let root = formal[parsed.root as usize];
    for (i, lit) in parsed.lits.iter().enumerate() {
        let Lit::StepProduct(op, _) = lit else {
            continue;
        };
        let needed = match op {
            Un::Y => Y,
            Un::Z => Z,
            _ => X,
        };
        let outside = if free[parsed.root as usize] { root } else { 0 };
        if (outside | formal[i]) & needed == 0 {
            return Err("a coordinate needs a point, vector or line".into());
        }
    }
    parsed.uses_var = root != 0;
    Ok(())
}
