use std::borrow::Cow;

use geo_kernel::script::{split_call, unquoted};
use geo_kernel::{Construction, Id};

/// Project replay syntax into GeoElement.getDefinition's public syntax.
/// Commands use their construction inputs, as in AlgoElement.getDefinition.
/// The extra arguments of saved objects belong to XML and replay.
pub(in crate::workbench) fn public<'a>(c: &Construction, id: Id, source: &'a str) -> Cow<'a, str> {
    rewrite(c, id, source, 0)
}

fn rewrite<'a>(c: &Construction, id: Id, source: &'a str, depth: usize) -> Cow<'a, str> {
    if !source.contains('$') {
        return source.into();
    }
    let Some((at, end)) = internal_call(source) else {
        return source.into();
    };
    if depth == 32 {
        return "?".into();
    }

    let call = &source[at..end];
    let replacement = public_call(c, id, call, depth);
    if at == 0 && end == source.len() {
        return replacement;
    }

    let mut out = String::new();
    let mut rest = source;
    let (mut at, mut end) = (at, end);
    let mut replacement = replacement;
    loop {
        out.push_str(&rest[..at]);
        out.push_str(&replacement);
        rest = &rest[end..];
        let Some(next) = internal_call(rest) else {
            out.push_str(rest);
            return out.into();
        };
        (at, end) = next;
        replacement = public_call(c, id, &rest[at..end], depth);
    }
}

/// Finds a journal call in a definition, including calls inside arguments
/// or lists. Quoted text and spreadsheet references such as $A$1 are literal.
fn internal_call(source: &str) -> Option<(usize, usize)> {
    let (at, open) = unquoted(source).find_map(|(at, ch)| {
        if ch != '$' {
            return None;
        }
        let name = &source[at + 1..];
        if !name.starts_with(|c: char| c.is_ascii_lowercase()) {
            return None;
        }
        let end = name.find(|c: char| !c.is_ascii_alphanumeric())?;
        (name.as_bytes()[end] == b'(').then_some((at, at + 1 + end))
    })?;
    let mut balance = 0;
    for (offset, ch) in unquoted(&source[open..]) {
        match ch {
            '(' => balance += 1,
            ')' => {
                balance -= 1;
                if balance == 0 {
                    return Some((at, open + offset + 1));
                }
            }
            _ => {}
        }
    }
    None
}

fn public_call<'a>(c: &Construction, id: Id, call: &'a str, depth: usize) -> Cow<'a, str> {
    let Some((name, args)) = split_call(call) else {
        return "?".into();
    };
    let depth = depth + 1;
    let command = |name, args: &[&str]| -> Cow<'a, str> {
        let args: Vec<_> = args.iter().map(|arg| rewrite(c, id, arg, depth)).collect();
        format!("{name}({})", args.join(", ")).into()
    };
    match (name, args.as_slice()) {
        ("$arg" | "$point", [expression])
        | ("$saved", [_, expression])
        | ("$clip", [expression, ..])
        | ("$slider", [expression, ..]) => rewrite(c, id, expression, depth),
        ("$point" | "$vector", [x, y]) => format!(
            "({}, {})",
            rewrite(c, id, x, depth),
            rewrite(c, id, y, depth)
        )
        .into(),
        ("$pointOnPath", [path, ..]) => command("Point", &[*path]),
        ("$pointInRegion", [region, ..]) => command("PointIn", &[*region]),
        ("$functionInterval", args) => command("Function", args),
        ("$regularPolygon", [a, b, count, ..]) => command("Polygon", &[*a, *b, *count]),
        ("$polygon", args) => command("Polygon", args),
        ("$invertVector", args) => command("Mirror", args),
        ("$inputBox", _) => match c.input_box_link(id) {
            Some(link) => command("Textfield", &[c.label(link)]),
            None => "Textfield()".into(),
        },
        ("$checkBox" | "$homogeneousPoint", _) => crate::describe::object_text(c, id).into(),
        ("$button" | "$image" | "$penStroke", _) => c.label(id).to_owned().into(),
        ("$cell", _) => geo_kernel::spreadsheet::stored_input(call)
            .map(|input| {
                rewrite(c, id, input.strip_prefix('=').unwrap_or(&input), depth).into_owned()
            })
            .unwrap_or_else(|| "?".into())
            .into(),
        // Output slots normally inherit the parent's public command from
        // Log::grown_groups. A detached slot has no independent command.
        ("$boundarySlot", [owner, ..]) => c
            .id(owner)
            .and_then(|owner| c.command_source(owner))
            .filter(|source| !source.starts_with("$boundarySlot("))
            .map_or_else(
                || "?".into(),
                |source| rewrite(c, id, source, depth).into_owned().into(),
            ),
        // These frozen snapshots have no standalone reference definition.
        // Show the object's value when it has one. Nested frozen geometry
        // has no individual journal label.
        ("$frozenArc", _)
            if matches!(c.kind(id), geo_kernel::Kind::Arc | geo_kernel::Kind::Sector) =>
        {
            crate::describe::object_text(c, id).into()
        }
        // Journal directives record settings or replay state, never an
        // object's definition. Unknown internal calls have no public form.
        _ => "?".into(),
    }
}
