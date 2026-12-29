use std::borrow::Cow;

use geo_kernel::algo::stroke::saved_coords;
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
        return object_value(c, id);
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
        return object_value(c, id);
    };
    let depth = depth + 1;
    let command = |name, args: &[&str]| -> Cow<'a, str> {
        let args: Vec<_> = args.iter().map(|arg| rewrite(c, id, arg, depth)).collect();
        format!("{name}({})", args.join(", ")).into()
    };
    match (name, args.as_slice()) {
        ("$arg" | "$commandParameter" | "$point" | "$double", [expression])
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
        ("$swappedLineConic", args) => command("Intersect", args),
        ("$inputBox", _) => match c.input_box_link(id) {
            Some(link) => command("Textfield", &[c.label(link)]),
            None => "Textfield()".into(),
        },
        ("$checkBox" | "$homogeneousPoint" | "$implicitCoefficients", _) => object_value(c, id),
        // The unnamed stroke that a copy reads is an argument of its
        // command (`AlgoLocusStroke.getDefinition`).
        ("$penStroke" | "$penStrokeRaw", _) => c
            .attached_stroke_source(id)
            .filter(|&source| c.label(source).starts_with('\0'))
            .and_then(|source| c.stroke(source))
            .map_or_else(
                || c.label(id).to_owned(),
                |stroke| format!("PenStrokeBezier[{}]", saved_coords(stroke)),
            )
            .into(),
        ("$button" | "$image", _) => c.label(id).to_owned().into(),
        ("$cell", _) => geo_kernel::spreadsheet::stored_input(call)
            .map(|input| {
                rewrite(c, id, input.strip_prefix('=').unwrap_or(&input), depth).into_owned()
            })
            .unwrap_or_else(|| object_value(c, id).into_owned())
            .into(),
        // Output slots normally inherit the parent's public command from
        // Log::grown_groups. A detached slot has no independent command.
        ("$boundarySlot", [owner, ..]) => c
            .id(owner)
            .and_then(|owner| c.command_source(owner))
            .filter(|source| !source.starts_with("$boundarySlot("))
            .map_or_else(
                || object_value(c, id),
                |source| rewrite(c, id, source, depth).into_owned().into(),
            ),
        // These frozen snapshots have no standalone reference definition.
        // Show the object's value when it has one. Nested frozen geometry
        // has no individual journal label.
        ("$frozenArc" | "$frozenLocus", _) => object_value(c, id),
        _ => object_value(c, id),
    }
}

fn object_value<'a>(c: &Construction, id: Id) -> Cow<'a, str> {
    let value = crate::describe::object_text(c, id);
    if value.is_empty() || value == "?" || internal_call(&value).is_some() {
        c.label(id).to_owned().into()
    } else {
        value.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs, path::Path};

    #[test]
    fn swapped_intersection_uses_the_public_command_in_both_editors() {
        let mut w = crate::workbench::Workbench::from_script(
            "g: y = 0\nc = Circle((0, 0), 2)\n{P, Q} = $swappedLineConic(g, c)",
        )
        .unwrap();
        for name in ["P", "Q"] {
            assert_eq!(w.shown_definition(name).as_deref(), Some("Intersect(g, c)"));
        }
        w.refresh_rows();
        assert!(w.rows().iter().any(|row| row.head == "P = Intersect(g, c)"));
    }

    #[test]
    fn journal_definition_forms_have_public_text() {
        let c = geo_kernel::script::load("P = (1, 2)").unwrap();
        let id = c.id("P").unwrap();
        let cases = [
            ("$arg(P)", "P"),
            ("$boundarySlot(P, 2)", "(1, 2)"),
            ("$button()", "P"),
            (r#"$cell("=A1 + 1")"#, "A1 + 1"),
            ("$checkBox(true)", "(1, 2)"),
            ("$clip(Union(a, b), 1, 8, 8)", "Union(a, b)"),
            (
                "$commandParameter(g(x) + Derivative(g))",
                "g(x) + Derivative(g)",
            ),
            ("$double(0.1)", "0.1"),
            ("$double(1.2 rad)", "1.2 rad"),
            ("$frozenArc(0)", "(1, 2)"),
            ("$frozenLocus(0)", "(1, 2)"),
            ("$functionInterval(f, 1, 2)", "Function(f, 1, 2)"),
            ("$homogeneousPoint(1, 2, 1)", "(1, 2)"),
            ("$image()", "P"),
            ("$implicitCoefficients(P, [])", "(1, 2)"),
            ("$inputBox()", "Textfield()"),
            ("$invertVector(v, P)", "Mirror(v, P)"),
            ("$penStroke()", "P"),
            ("$penStrokeRaw()", "P"),
            ("$point(1, 2)", "(1, 2)"),
            ("$pointInRegion(r, 1, 2)", "PointIn(r)"),
            ("$pointOnPath(c, 1, 2)", "Point(c)"),
            ("$polygon(P, Q, R)", "Polygon(P, Q, R)"),
            ("$regularPolygon(P, Q, 5, 6)", "Polygon(P, Q, 5)"),
            ("$saved(0, $point(1, 2))", "(1, 2)"),
            ("$slider(2, 0, 5)", "2"),
            ("$swappedLineConic(g, c)", "Intersect(g, c)"),
            ("$vector(1, 2)", "(1, 2)"),
        ];
        let mut classified: BTreeSet<_> = cases
            .into_iter()
            .map(|(call, expected)| {
                assert_eq!(public(&c, id, call), expected, "{call}");
                split_call(call).unwrap().0.to_owned()
            })
            .collect();
        // Settings, saved state and the export test's deliberately
        // unrecognised form never supply an object's definition.
        classified.extend(
            [
                "$angleStyle",
                "$breakpoint",
                "$checkboxStyle",
                "$coordStyle",
                "$auxiliary",
                "$drawingStyle",
                "$equationCoefficients",
                "$equationType",
                "$imageAsset",
                "$imageCorners",
                "$keptLabels",
                "$movePoints",
                "$numberRounding",
                "$objectAppearance",
                "$objectViews",
                "$outlyingIntersections",
                "$protocolOrder",
                "$refreshInequalityHelpers",
                "$resetCommandVariables",
                "$resetInequalityHelpers",
                "$resetTextBoxes",
                "$resetTransformOutputs",
                "$samplingView",
                "$settleConicIntersections",
                "$showObject",
                "$sliderAnimation",
                "$sliderRandom",
                "$sliderStyle",
                "$spreadsheetDrag",
                "$symbolic",
                "$textProperties",
                "$tool",
                "$unlisted",
            ]
            .map(str::to_owned),
        );

        fn check(dir: &Path, classified: &BTreeSet<String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    check(&path, classified);
                } else if path.extension().is_some_and(|ext| ext == "rs")
                    && !path.ends_with("rows/definition.rs")
                {
                    let source = fs::read_to_string(&path).unwrap();
                    for (at, _) in source.match_indices('$') {
                        let tail = &source[at + 1..];
                        let end = tail
                            .find(|c: char| !c.is_ascii_alphanumeric())
                            .unwrap_or(tail.len());
                        if tail.starts_with(|c: char| c.is_ascii_lowercase())
                            && tail[end..].starts_with(['(', '"'])
                        {
                            let name = &source[at..at + 1 + end];
                            assert!(
                                classified.contains(name),
                                "{}: {name} has no public-text test or directive classification",
                                path.display()
                            );
                        }
                    }
                }
            }
        }
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        check(&crate_dir.join("src"), &classified);
        check(&crate_dir.join("../geo-import/src"), &classified);
    }
}
