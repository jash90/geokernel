// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoParseToNumberOrFunction.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ParseToFunction(text)`: a function whose tree is the text parsed at
//! every update (`AlgoParseToNumberOrFunction`), kept as a calculus
//! record so that sampling never parses.

use crate::expr::{self, Parsed, Ty};
use crate::kernel::{Construction, Id, Kind};

/// The text argument of `ParseToFunction`: a text object, or a hidden one
/// made from a string or a text expression.
pub(crate) fn text_argument(c: &mut Construction, arg: &str) -> Option<u32> {
    if let Ok(id) = crate::script::object(c, arg) {
        return (c.kind(id) == Kind::Text).then_some(id.0 as u32);
    }
    let label = format!("\0arg{}", c.len());
    expr::argument_object(c, arg, &label, Kind::Text).then_some(())?;
    c.id(&label).map(|id| id.0 as u32)
}

/// The tree of the current text of `text`, as `evaluateToFunction` reads
/// it. `None` when it is no function of `x`, or when it names an object
/// made from the text (the function itself or a dependent of it), which
/// `updateReferences` leaves undefined.
pub(crate) fn tree(c: &Construction, text: Id) -> Option<Parsed> {
    let source = c.text(text)?;
    // `f(x) = 3x + 1`: the definition of a function
    let body = match source.split_once('=') {
        Some((head, body))
            if head.trim_end().ends_with("(x)")
                && !body.starts_with('=')
                && !head.ends_with(['<', '>', '!']) =>
        {
            body
        }
        _ => source,
    };
    let parsed = expr::parse_text(c, body)?;
    if parsed.uses_y || !matches!(parsed.tys[parsed.root as usize], Ty::Num(_) | Ty::Bool) {
        return None;
    }
    let made_from_text = descendants(c, text);
    parsed
        .parents
        .iter()
        .all(|parent| !made_from_text.contains(&parent.0))
        .then_some(parsed)
}

/// The arguments of `ParseToFunction(text, list)`: a text and a list, each
/// an object or a hidden one; `None` for any other pair.
pub(crate) fn nvar_arguments(c: &mut Construction, text: &str, vars: &str) -> Option<(u32, u32)> {
    let list = match crate::script::object(c, vars) {
        Ok(id) => (c.kind(id) == Kind::List).then_some(id)?,
        Err(_) => {
            if !vars.trim_start().starts_with('{') {
                return None;
            }
            let label = format!("\0arg{}", c.len());
            expr::argument_object(c, vars, &label, Kind::List).then_some(())?;
            c.id(&label)?
        }
    };
    let text = text_argument(c, text)?;
    Some((text, list.0 as u32))
}

/// The tree of `ParseToFunction(text, list)`: the text parsed as a
/// function of the variables the texts of the list name
/// (`registerFunctionVariable`); an empty list leaves `x` and `y`.
pub(crate) fn nvar_tree(c: &Construction, text: Id, vars: Id) -> Option<expr::Entry> {
    let source = c.text(text)?;
    let list = c.elements(vars)?;
    let mut names: Vec<&str> = list
        .iter()
        .filter_map(|item| match item {
            expr::Element::Text(name) => Some(name),
            _ => None,
        })
        .collect();
    if names.is_empty() {
        names = vec!["x", "y"];
    }
    // as many variables as a function of several variables takes, each a
    // name of its own
    let distinct: std::collections::HashSet<_> = names.iter().collect();
    if !(2..=17).contains(&names.len())
        || distinct.len() != names.len()
        || !names.iter().all(|name| crate::script::is_variable(name))
    {
        return None;
    }
    let parsed = expr::parse_nvar_text(c, source, &names)?;
    let made_from_text = descendants(c, text);
    parsed
        .parents
        .iter()
        .all(|parent| !made_from_text.contains(&parent.0))
        .then(|| expr::function_nvar_entry(c, parsed, &names))
}

/// The objects that read `id`, directly or not.
fn descendants(c: &Construction, id: Id) -> Vec<usize> {
    let mut seen = vec![id.0];
    let mut pending = vec![id];
    while let Some(parent) = pending.pop() {
        for child in c.children(parent) {
            expr::charge(1);
            if !seen.contains(&child.0) {
                seen.push(child.0);
                pending.push(child);
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use crate::kernel::{Construction, Value};
    use crate::script::load;

    #[test]
    fn a_parsed_function_follows_its_text() {
        let mut c = load(
            "t1 = \"x^2\"\nf = ParseToFunction(t1)\na = f(3)\ng = ParseToFunction(\"x+\")\n\
             h = ParseToFunction(\"y\")\nk = ParseToFunction(\"f(x) = 3x + 1\")\nb = k(1)",
        )
        .unwrap();
        let value = |c: &Construction, name: &str| c.value(c.id(name).unwrap());
        assert_eq!(value(&c, "a"), Value::Number(9.0));
        assert_eq!(value(&c, "g"), Value::Undefined);
        assert_eq!(value(&c, "h"), Value::Undefined);
        assert_eq!(value(&c, "b"), Value::Number(4.0));
        crate::script::exec(&mut c, "t1 = \"x^3\"").unwrap();
        assert_eq!(value(&c, "a"), Value::Number(27.0));
        // a text that names the function itself leaves it undefined
        crate::script::exec(&mut c, "t1 = \"f(x) + 1\"").unwrap();
        assert_eq!(value(&c, "f"), Value::Undefined);
        assert_eq!(value(&c, "a"), Value::Undefined);
    }

    #[test]
    fn a_text_with_a_list_of_variables_is_a_function_of_them() {
        // `CommandsTest.cmdParseToFunction`
        let mut c = load(
            "f = ParseToFunction(\"x+y\", {})\nt = \"u+v\"\ng = ParseToFunction(t, {\"u\", \"v\"})\n\
             h = ParseToFunction(\"x+\", {})\na = f(1, 2)\nb = g(3, 4)",
        )
        .unwrap();
        let value = |c: &Construction, name: &str| c.value(c.id(name).unwrap());
        assert_eq!(value(&c, "f"), Value::FunctionNVar);
        assert_eq!(value(&c, "h"), Value::Undefined);
        assert_eq!(value(&c, "a"), Value::Number(3.0));
        assert_eq!(value(&c, "b"), Value::Number(7.0));
        let variables = |c: &Construction, name: &str| {
            c.function_variable(c.id(name).unwrap()).map(str::to_owned)
        };
        assert_eq!(variables(&c, "f").as_deref(), Some("x, y"));
        assert_eq!(variables(&c, "g").as_deref(), Some("u, v"));
        crate::script::exec(&mut c, "t = \"u v\"").unwrap();
        assert_eq!(value(&c, "b"), Value::Number(12.0));
        // a variable of no list text, or one name twice
        crate::script::exec(&mut c, "t = \"u + w\"").unwrap();
        assert_eq!(value(&c, "g"), Value::Undefined);
        let k = crate::script::exec(&mut c, "k = ParseToFunction(\"u\", {\"u\", \"u\"})");
        assert!(k.is_err() || value(&c, "k") == Value::Undefined);
    }
}
