//! Binding and restoring the parameters of functions that contain
//! bare function operands, command results, or a sum over a local name.

use super::{
    add_entry, children, entry, eval, function_entry, function_tree, lex, parse, AngleStyle,
    CallOp, Construction, Def, Entry, ExprDef, Id, IfMode, Kind, Lit, Node, Variable,
};

/// GeoFunction.applyNumberSymb takes its variable from the function
/// operand. A bare parameter replaces that variable. In a compound numeric
/// expression only matching names are replaced, so a different free
/// parameter makes GeoFunction.validate fail. Resolve this at creation:
/// a later change of the source's variable leaves this binding intact.
pub(super) fn function_with_variable(
    c: &mut Construction,
    name: &str,
    parsed: parse::Parsed,
    heading: &str,
) -> Result<Id, String> {
    let mut entry = function_entry(c, function_tree(c, parsed, false)?);
    entry.variable = operand_variable(c, &entry, heading, false)?;
    bind_function_sums(c, &mut entry, heading, false)?;
    add_entry(c, name, entry, Kind::Function, AngleStyle::Unbounded, false)
        .map_err(|e| e.to_string())
}

/// FunctionFold gives the sum its own x. A bare function such as h
/// in h + Sum(k t, k, 1, 3) can supply a different variable. In that
/// case the sum's x prints as x but receives no argument.
fn bind_function_sums(
    c: &Construction,
    e: &mut Entry,
    heading: &str,
    saved: bool,
) -> Result<bool, String> {
    let len = e.nodes.len();
    let mut inside = Vec::new();
    for node in &e.nodes {
        if let Node::Call(CallOp::SumFold, first, 4) = *node {
            if inside.is_empty() {
                inside.resize(len, false);
            }
            inside[first as usize] = true;
        }
    }
    if inside.is_empty() {
        if e.lits
            .iter()
            .any(|lit| matches!(lit, Lit::FoldParameter(_)))
        {
            return Err("unbound variable in a list expression".into());
        }
        return Ok(false);
    }
    let mut implicit = vec![false; len];
    let mut operand = None;
    for (i, node) in e.nodes.iter().enumerate().rev() {
        if inside[i] {
            for j in children(node) {
                inside[j as usize] = true;
            }
        } else if let Node::Apply(id, arg) = *node {
            if matches!(e.lits[i], Lit::FunctionOperand) || is_command_operand(c, id) {
                implicit[arg as usize] = true;
                operand = c.function_variable(id);
            }
        }
    }
    let (mut local, mut outer, mut extra) = (false, false, None);
    for (i, n) in e.nodes.iter().enumerate() {
        if !matches!(n, Node::Var) || implicit[i] {
            continue;
        }
        if let Lit::FoldParameter(name) = e.lits[i] {
            if !inside[i] && !saved {
                return Err("unbound variable outside a sum".into());
            }
            if extra.replace(name).is_some_and(|old| old != name) {
                return Err(
                    "a sum with several parameters needs a function of several variables".into(),
                );
            }
        } else if inside[i] {
            local = true;
        } else {
            outer = true;
        }
    }
    if !local && extra.is_none() {
        return Ok(false);
    }
    // A direct variable beside the fold adopts the parameter for
    // the whole expression, even below an outer addition or product.
    let mut contains_fold = vec![false; len];
    let mut bare = false;
    let formal = |i: u32| {
        matches!(e.nodes[i as usize], Node::Var)
            && !matches!(e.lits[i as usize], Lit::FoldParameter(_))
    };
    for (i, node) in e.nodes.iter().enumerate() {
        contains_fold[i] = matches!(node, Node::Call(CallOp::SumFold, ..))
            || children(node).any(|child| contains_fold[child as usize]);
        if let Node::Bin(_, a, b) = *node {
            bare |= (contains_fold[a as usize] && formal(b))
                || (contains_fold[b as usize] && formal(a));
        }
    }
    let multiple = extra.is_some() && local;
    let active = if multiple {
        // FunctionVarCollector visits distinct unregistered names in
        // sorted order when the local and the heading coincide.
        heading.min(extra.unwrap_or(heading))
    } else if let Some(name) = operand {
        if outer && bare && name == "x" {
            heading
        } else if outer && heading != "x" && name != heading {
            return Err("invalid parameter beside a sum of functions".into());
        } else {
            name
        }
    } else if outer && bare {
        heading
    } else if outer && heading != "x" && !saved {
        return Err("invalid function: enter an explicit function in x".into());
    } else {
        "x"
    };
    for (i, (node, lit)) in e.nodes.iter_mut().zip(&mut e.lits).enumerate() {
        if !matches!(node, Node::Var) || implicit[i] {
            continue;
        }
        let symbol = if multiple || !inside[i] {
            if let Lit::FoldParameter(s) = *lit {
                s
            } else {
                heading
            }
        } else if bare && outer && active == heading {
            heading
        } else {
            "x"
        };
        if symbol != active {
            *node = Node::Num(0.0);
            *lit = Lit::DetachedParameter(symbol.into());
        } else if matches!(lit, Lit::FoldParameter(_)) {
            *lit = Lit::default();
        }
    }
    if e.variable(c) != active {
        e.variable = (active != "x").then(|| Variable::Named(active.into()));
    }
    Ok(true)
}

/// Only the file reader accepts an old FunctionVariable alongside the
/// variable of a nested command. The input bar validates the two names.
pub(crate) fn saved_command_function(
    c: &mut Construction,
    label: &str,
    text: &str,
    heading: &str,
) -> Result<Id, String> {
    let parsed = if heading == "x" {
        parse::named_body(c, text, heading)?
    } else {
        parse::saved_variable(c, text, heading)?
    };
    let mut entry = function_entry(c, function_tree(c, parsed, false)?);
    let variable = operand_variable(c, &entry, heading, true)?;
    entry.variable = variable.clone();
    if bind_function_sums(c, &mut entry, heading, true)? {
        return add_entry(
            c,
            label,
            entry,
            Kind::Function,
            AngleStyle::Unbounded,
            false,
        )
        .map_err(|e| e.to_string());
    }
    let Some(Variable::Command { node, ref name }) = variable else {
        return Err("no command provides the saved parameter".into());
    };
    if heading == name.as_ref() || !detach_parameter(&mut entry, node, heading) {
        return Err("no separate function parameter".into());
    }
    entry.variable = variable;
    add_entry(
        c,
        label,
        entry,
        Kind::Function,
        AngleStyle::Unbounded,
        false,
    )
    .map_err(|e| e.to_string())
}

fn operand_variable(
    c: &Construction,
    parsed: &Entry,
    heading: &str,
    saved: bool,
) -> Result<Option<Variable>, String> {
    #[derive(Default, Clone, Copy)]
    struct Symbols {
        source: Option<(Id, Option<u32>)>,
        formal: bool,
        adopted: bool,
    }

    impl Symbols {
        fn merge(&mut self, child: Self) {
            self.source = self.source.or(child.source);
            self.formal |= child.formal;
            self.adopted |= child.adopted;
        }
    }

    if super::has_fold_variable(parsed) {
        return Ok(None);
    }
    let named = |name: &str| (name != "x").then(|| Variable::Named(name.into()));
    if !parsed
        .nodes
        .iter()
        .any(|node| matches!(node, Node::Apply(..) | Node::FunctionObject(_)))
    {
        return Ok(named(heading));
    }
    let mut symbols: Vec<Symbols> = Vec::with_capacity(parsed.nodes.len());
    for (i, &node) in parsed.nodes.iter().enumerate() {
        let mut current = Symbols::default();
        match node {
            Node::Apply(id, arg)
                if matches!(parsed.nodes[arg as usize], Node::Var)
                    && (matches!(parsed.lits[i], Lit::FunctionOperand)
                        || is_command_operand(c, id)) =>
            {
                current.source = Some((id, is_command_operand(c, id).then_some(i as u32)));
            }
            Node::If(IfMode::Algo, ..) => {
                if let Some(id) = command_variable_source(c, parsed, i as u32) {
                    current.source = Some((id, Some(i as u32)));
                } else {
                    for child in children(&node) {
                        current.merge(symbols[child as usize]);
                    }
                }
            }
            Node::Var => current.formal = true,
            // A fold creates its own function, evaluated at the outer variable.
            Node::Call(CallOp::SumFold | CallOp::Fold, ..) => (),
            _ => {
                for child in children(&node) {
                    current.merge(symbols[child as usize]);
                }
                if let Node::Bin(_, a, b) = node {
                    current.adopted |= current.source.is_some()
                        && (matches!(parsed.nodes[a as usize], Node::Var)
                            || matches!(parsed.nodes[b as usize], Node::Var));
                }
            }
        }
        symbols.push(current);
    }
    let root = symbols[parsed.root as usize];
    let Some((source, command)) = root.source.filter(|_| !root.adopted) else {
        return Ok(named(heading));
    };
    let variable = c.function_variable(source).unwrap_or("x");
    let has_sum_in_x = heading == "x"
        && parsed
            .nodes
            .iter()
            .any(|n| matches!(n, Node::Call(CallOp::SumFold, ..)));
    if root.formal && variable != heading && !has_sum_in_x && !(saved && command.is_some()) {
        return Err(format!(
            "invalid function: enter an explicit function in {variable}"
        ));
    }
    Ok(match command {
        Some(node) => Some(Variable::Command {
            node,
            name: variable.into(),
        }),
        None => named(variable),
    })
}

fn is_command_operand(c: &Construction, id: Id) -> bool {
    // CmdDataFunction.simplify explicitly applies a data function to
    // the enclosing variable. It does not choose the variable itself.
    use crate::algo::calculus::CalculusDef;
    c.label(id).starts_with('\0')
        && !matches!(
            c.def(id),
            Def::Calculus(CalculusDef::Data { .. } | CalculusDef::EmptyData)
        )
}

fn command_variable_source(c: &Construction, entry: &Entry, node: u32) -> Option<Id> {
    match *entry.nodes.get(node as usize)? {
        Node::Apply(id, _) => Some(id),
        Node::If(IfMode::Algo, ..) => {
            let meter = eval::Lists::new(Vec::new());
            let ctx = eval::Ctx::<true> {
                meter: Some(&meter),
                ..eval::Ctx::new(c, entry, &eval::Env::None)
            };
            let mut selected = node;
            for _ in 0..parse::MAX_DEPTH {
                match entry.nodes[selected as usize] {
                    Node::If(IfMode::Algo, _, first, _) => {
                        // An undefined If still takes its type and parameter
                        // from the first alternative.
                        selected = ctx.if_alternative(selected).unwrap_or(first);
                        if meter.over() {
                            return None;
                        }
                    }
                    Node::FunctionObject(id) if c.kind(id) == Kind::Function => return Some(id),
                    Node::Apply(id, arg) if matches!(entry.nodes[arg as usize], Node::Var) => {
                        return Some(id)
                    }
                    _ => return None,
                }
            }
            None
        }
        _ => None,
    }
}

/// A command reopens on its own variable. The explicit variable in
/// the other operand is then a separate FunctionVariable, which still
/// prints its old name but no longer receives the argument.
fn detach_parameter(entry: &mut Entry, command: u32, formal: &str) -> bool {
    let mut bound = vec![false; entry.nodes.len()];
    bound[command as usize] = true;
    for (i, node) in entry.nodes.iter().enumerate().rev() {
        if bound[i] {
            for child in children(node) {
                bound[child as usize] = true;
            }
        }
    }
    let symbol: std::sync::Arc<str> = formal.into();
    let mut changed = false;
    for (i, node) in entry.nodes.iter_mut().enumerate() {
        if !bound[i] && matches!(node, Node::Var) {
            *node = Node::Num(0.0);
            entry.lits[i] = Lit::DetachedParameter(symbol.clone());
            changed = true;
        }
    }
    changed
}

/// A bare function becomes an explicit call on save. In g + Derivative(g),
/// g chooses the variable initially, then the command chooses it when
/// the saved expression g(x) + Derivative(g) is parsed.
pub(crate) fn rebinds_on_read(c: &Construction, d: ExprDef) -> bool {
    if changed_command_variable(c, d).is_some() {
        return true;
    }
    let e = entry(c, d);
    if saved_sum(e) {
        return true;
    }
    e.lits.iter().any(|lit| matches!(lit, Lit::FunctionOperand))
        && e.nodes.iter().any(|node| match *node {
            Node::Apply(id, _) => is_command_operand(c, id),
            Node::If(IfMode::Algo, ..) => true,
            _ => false,
        })
}

fn changed_command_variable(c: &Construction, d: ExprDef) -> Option<&str> {
    let e = entry(c, d);
    let Some(Variable::Command { node, name }) = &e.variable else {
        return None;
    };
    let variable = command_variable_source(c, e, *node).and_then(|id| c.function_variable(id))?;
    (variable != name.as_ref()).then_some(variable)
}

pub(crate) fn reset_command_variable(c: &mut Construction, d: ExprDef) -> bool {
    let Some(variable) = changed_command_variable(c, d) else {
        return false;
    };
    let Some(Variable::Command { node, name }) = &entry(c, d).variable else {
        return false;
    };
    let (node, old, name) = (*node, name.clone(), Box::<str>::from(variable));
    let entry = &mut c.exprs.entries[d.index as usize];
    detach_parameter(entry, node, &old);
    // If the original spelling is in use again, its explicit variables
    // receive the argument again on this read.
    for (node, lit) in entry.nodes.iter_mut().zip(&mut entry.lits) {
        if matches!(lit, Lit::DetachedParameter(previous) if previous.as_ref() == name.as_ref()) {
            *node = Node::Var;
            *lit = Lit::default();
        }
    }
    entry.variable = Some(Variable::Command { node, name });
    true
}

/// Desktop saves the resolved heading and the application introduced
/// by function arithmetic. A command in the same expression (notably
/// Derivative) stays a command and binds again at load time.
fn saved_sum(e: &Entry) -> bool {
    e.nodes
        .iter()
        .any(|node| matches!(node, Node::Call(CallOp::SumFold, ..)))
        && e.lits
            .iter()
            .any(|lit| matches!(lit, Lit::DetachedParameter(_)))
}

/// A journal read resolves function sums in the same context as XML.
pub fn saved_function_replay(
    c: &Construction,
    id: Id,
    heading: &str,
    body: &str,
) -> Option<String> {
    let line = saved_function_expression(c, id, heading, body)?;
    let Def::Expr(d) = c.def(id) else {
        return Some(line);
    };
    if saved_sum(entry(c, d)) {
        let (head, body) = line.split_once('=')?;
        // If a former formal is now the bound index (Sum(t,t,...)),
        // read it as an ordinary numeric fold under the new heading.
        if !crate::bound::Bound::of_saved_text(body, false)
            .free_tokens()
            .any(|token| matches!(token, "t" | "x") && c.id(token).is_none())
        {
            return Some(line);
        }
        return Some(format!(
            "{} = $commandParameter({})",
            head.trim_end(),
            body.trim_start()
        ));
    }
    Some(line)
}

/// The expression that will supply a function's variables on reopening.
pub fn saved_function_expression(
    c: &Construction,
    id: Id,
    heading: &str,
    body: &str,
) -> Option<String> {
    use lex::{tokens, Tok};
    let Def::Expr(d) = c.def(id) else { return None };
    if c.kind(id) != Kind::Function {
        return None;
    }
    let e = entry(c, d);
    let variable = e.variable(c);
    // On the next read, an explicit argument left over from the old
    // heading of a function sum is unbound. The file restores f(x) = ?.
    if saved_sum(e)
        && e.nodes.iter().any(|node| {
            matches!(node,Node::Apply(_,arg)
        if matches!(&e.lits[*arg as usize], Lit::DetachedParameter(old) if c.id(old).is_none()))
        })
    {
        return Some(format!("{}(x) = ?", c.label(id)));
    }
    let (label, formal) = if heading == c.label(id) {
        (heading, variable)
    } else {
        heading.strip_suffix(')')?.split_once('(')?
    };
    let formal = formal.trim();
    if label.trim_end() != c.label(id) || !crate::script::is_variable(formal) {
        return None;
    }
    let fold = e
        .nodes
        .iter()
        .any(|n| matches!(n, Node::Call(CallOp::SumFold, ..)));
    let mut implicit = std::collections::BTreeSet::new();
    let mut command = matches!(e.variable, Some(Variable::Command { .. }));
    for (node, literal) in e.nodes.iter().zip(&e.lits) {
        if let Node::Apply(source, arg) = *node {
            if matches!(literal, Lit::FunctionOperand) {
                implicit.insert(source);
            } else if is_command_operand(c, source) && matches!(e.nodes[arg as usize], Node::Var) {
                command = true;
            }
        }
    }
    if implicit.is_empty() && ((!command && !fold) || formal == variable) {
        return None;
    }
    if body.starts_with("$commandParameter(") {
        return None;
    }
    let detached = e
        .lits
        .iter()
        .any(|lit| matches!(lit,Lit::DetachedParameter(name) if name.as_ref()==formal));
    let scope = crate::bound::Bound::of_saved_text(body, false);
    let tokens = tokens(body).ok()?;
    let mut result = format!("{}({variable}) = ", c.label(id));
    let mut end = 0;
    for (at, token) in tokens.iter().enumerate() {
        let Tok::Name { text, call: false } = &token.tok else {
            continue;
        };
        if scope.binds(text, token.start) {
            continue;
        }
        let parameter = text == formal
            && formal != variable
            && !detached
            && !(fold && scope.scoped(token.start));
        if !parameter {
            let Some(source) = c.id(text) else { continue };
            if !implicit.contains(&source) {
                continue;
            }
            if parse::whole_object_argument(&tokens, at) {
                continue;
            }
        }
        result.push_str(&body[end..token.start]);
        if parameter {
            result.push_str(variable);
        } else {
            result.push_str(text);
            result.push('(');
            result.push_str(variable);
            result.push(')');
        }
        end = token.end;
        if result.len() > crate::spreadsheet::MAX_INPUT_BYTES {
            return None;
        }
    }
    if end == 0 && formal == variable {
        return None;
    }
    result.push_str(&body[end..]);
    (result.len() <= crate::spreadsheet::MAX_INPUT_BYTES).then_some(result)
}

/// CmdIf constructs its argument objects in input order. Both calls
/// supply arguments on creation, then only an argument whose own parents
/// changed runs again, even if its branch is currently unselected.
pub(super) fn define_call_choices(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    vector_label: Option<bool>,
) -> Option<Result<Id, String>> {
    let ("If", args) = crate::script::split_call(rhs)? else {
        return None;
    };
    let mut parts = Vec::with_capacity(args.len());
    let mut changed = false;
    for arg in args {
        let call = crate::script::split_call(crate::script::ungroup(arg));
        if call.is_some_and(|(callee, args)| {
            args.len() > 2
                && c.id(callee)
                    .is_some_and(|id| c.kind(id) == Kind::FunctionNVar)
        }) {
            let label = format!("\0arg{}", c.len());
            if let Err(error) = super::define_object(c, &label, arg, None) {
                return Some(Err(error));
            }
            parts.push(label);
            changed = true;
        } else {
            parts.push(arg.to_owned());
        }
    }
    if !changed {
        return None;
    }
    let rewritten = format!("If({})", parts.join(","));
    Some(
        super::define_object(c, name, &rewritten, vector_label)
            .inspect(|&id| c.remember_construction_source(id, rhs)),
    )
}
