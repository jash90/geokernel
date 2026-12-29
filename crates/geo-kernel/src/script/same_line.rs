//! Whether a line writes the definition an object has already, or the same
//! command with other constants.

use super::{assignment, normalize_calls, split_arguments, split_call, split_comment};
use super::{split_list_literal, ungroup};
use crate::expr::equation::split_equation;
use crate::expr::lex::{tokens, Tok};
use crate::expr::parse::parse_equation;
use crate::kernel::{brace_twin, Construction};

/// The deepest arguments that are compared one by one, and the most marks
/// around one of them.
const MAX_DEPTH: usize = 32;

/// Whether `line` writes the definition of the journal line `old`: the same
/// text but for its spaces, the brackets around an argument and the spelling
/// of the brackets of a command. `Construction.replace` compares the printed
/// definitions, which are the same for some other lines as well.
pub fn writes_again(c: &Construction, old: &str, line: &str) -> bool {
    match (definition(c, old), definition(c, line)) {
        (Some(old), Some(new)) => same(&old, &new, MAX_DEPTH),
        _ => false,
    }
}

/// Whether `line` writes the definition of the journal line `old`, or its
/// command with the same named objects and other constants, numbers or points:
/// `AlgoElement.setFrom` puts those into the algorithm that is there.
pub fn writes_other_constants(c: &Construction, old: &str, line: &str) -> bool {
    let (Some(old), Some(new)) = (definition(c, old), definition(c, line)) else {
        return false;
    };
    // One number, or the two of a point.
    let numbers = |source: &str| {
        let parts = split_arguments(ungroup(source))?;
        let constant = parts.iter().all(|part| c.constant_numeric_argument(part));
        constant.then_some(parts.len())
    };
    let named = |name: &str| c.id(name).or_else(|| c.id(&brace_twin(name)?));
    let other_constant = |old: &str, new: &str| {
        let (old, new) = (bare(old), bare(new));
        named(old).is_some_and(|id| named(new) == Some(id))
            || numbers(old).is_some_and(|n| numbers(new) == Some(n))
    };
    same(&old, &new, MAX_DEPTH)
        || match (split_call(bare(&old)), split_call(bare(&new))) {
            (Some((command, mut old)), Some((other, mut new))) => {
                // `CmdSpline` gives the degree 3 to a list alone.
                for args in [&mut old, &mut new] {
                    if command == "Spline" && args.len() == 1 {
                        args.push("3");
                    }
                }
                let mut pairs = old.iter().zip(&new);
                // split_call also splits "U + (1, 0)" with "U +" as
                // its head. Changing this sum rebuilds its dependents.
                super::is_identifier(command)
                    && command_name(command) == command_name(other)
                    && old.len() == new.len()
                    && pairs.all(|(old, new)| other_constant(old, new))
            }
            _ => false,
        }
}

/// The name of a command that a file writes with another one.
fn command_name(name: &str) -> &str {
    match name {
        "Mirror" => "Reflect",
        "CircleArc" => "CircularArc",
        "CircleSector" => "CircularSector",
        _ => name,
    }
}

/// Whether two right sides are read as the same expressions, whatever
/// brackets and signs they are written with.
pub fn reads_again(c: &Construction, old: &str, new: &str) -> bool {
    let read = |text| parse_equation(c, text).map(|side| (side.nodes, side.lits, side.root));
    let same = |old, new| read(old).is_ok_and(|old| read(new) == Ok(old));
    match (split_equation(old), split_equation(new)) {
        (Ok(old), Ok(new)) => same(old.0, new.0) && same(old.1, new.1),
        (Err(_), Err(_)) => same(old, new),
        _ => false,
    }
}

/// The right side of `line` in round brackets, or the input of its cell.
fn definition(c: &Construction, line: &str) -> Option<String> {
    let line = split_comment(line).0;
    let (_, rhs, _) = assignment(line)?;
    let input = crate::spreadsheet::stored_input(rhs);
    let rhs = input.as_deref().map_or(rhs, |input| {
        let input = input.trim();
        input.strip_prefix('=').unwrap_or(input)
    });
    let line = format!("x = {}", rhs.trim());
    let line = normalize_calls(c, &line).unwrap_or(line);
    Some(line["x = ".len()..].to_owned())
}

/// `source` without the mark of an imported argument and without brackets
/// around all of it. With more than `MAX_DEPTH` marks it stays as it is.
fn bare(whole: &str) -> &str {
    let mut source = whole;
    for _ in 0..=MAX_DEPTH {
        source = source.trim();
        let inner = match split_call(source) {
            Some(("$arg", args)) => match args[..] {
                [inner] => inner,
                _ => return source,
            },
            _ => ungroup(source),
        };
        // `(1, 2)` and `(1; 2)` are points.
        let one = split_arguments(inner).is_some_and(|args| args.len() == 1);
        if inner.len() == source.len() || !one || inner.contains(';') {
            return source;
        }
        source = inner;
    }
    whole
}

fn same(old: &str, new: &str, depth: usize) -> bool {
    let (old, new) = (bare(old), bare(new));
    if same_tokens(old, new) {
        return true;
    }
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    let all = |old: &[&str], new: &[&str]| {
        old.len() == new.len() && old.iter().zip(new).all(|(old, new)| same(old, new, depth))
    };
    if let (Some(old), Some(new)) = (split_list_literal(old), split_list_literal(new)) {
        return all(&old, &new);
    }
    if let (Some((command, old)), Some((other, new))) = (split_call(old), split_call(new)) {
        if command == other {
            return all(&old, &new);
        }
    }
    false
}

/// Whether two sources differ in their spaces alone. A number counts as it is
/// written.
fn same_tokens(old: &str, new: &str) -> bool {
    let (Ok(a), Ok(b)) = (tokens(old), tokens(new)) else {
        return false;
    };
    a.len() == b.len()
        && a.iter().zip(&b).all(|(a, b)| {
            a.tok == b.tok
                && (!matches!(a.tok, Tok::Num(_)) || old[a.start..a.end] == new[b.start..b.end])
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_around_an_argument_are_removed_up_to_a_bound() {
        let nested = |open: &str, depth| format!("{}k{}", open.repeat(depth), ")".repeat(depth));
        // Brackets go in one round, and each mark takes one of its own.
        assert_eq!(bare(&nested("(", 100)), "k");
        assert_eq!(bare(&nested("$arg(", MAX_DEPTH)), "k");
        let deeper = nested("$arg(", MAX_DEPTH + 1);
        assert_eq!(bare(&deeper), deeper);
    }

    #[test]
    fn a_command_takes_other_constants() {
        let c = crate::script::load(
            "O = (0, 0)\nA = (1, 0)\nr = 1\nc = Circle(O, 1)\ng = Tangent((3, 1), c)",
        )
        .unwrap();
        for (old, new, taken) in [
            ("Circle(O, 1)", "Circle[O, 1.5]", true),
            ("A + (1, 0)", "A + (2, 0)", false),
            ("Circle($arg(O), $arg(1))", "Circle(O, (2))", true),
            ("Circle(O, 1)", "Circle(O, 1 / 2 + 0.6)", true),
            ("Circle(O, sqrt(1.2))", "Circle(O, 1)", true),
            ("Circle((0, 0), r)", "Circle((0.1, 0), r)", true),
            // An argument without a name is made again, unless nothing changes.
            ("Circle((0, r), 1)", "Circle((0, r), 1)", true),
            ("Circle((0, r), 1)", "Circle((0, r), 2)", false),
            ("Circle(O, r)", "Circle(O, 2 r)", false),
            ("Circle(O, 1)", "Circle(A, 1)", false),
            ("Circle(O, 1)", "Circle(O, r)", false),
            ("Circle(O, 1)", "Circle(O, (1, 0))", false),
            ("Circle(O, 1)", "Sphere(O, 1)", false),
            ("Mirror((0, 1), c)", "Reflect((0, 2), c)", true),
            ("Reflect((0, 1), g_1)", "Reflect((0, 2), g_{1})", true),
            ("x^2 + r = 1", "x^2+r=1", true),
            ("x^2 + r = 1", "x^2 + r = 2", false),
        ] {
            let line = |rhs: &str| format!("c = {rhs}");
            let found = writes_other_constants(&c, &line(old), &line(new));
            assert_eq!(found, taken, "{old} -> {new}");
        }
    }

    #[test]
    fn a_line_is_compared_command_by_command() {
        let script = "f(x) = x^2\nA = (0, 0)\nB = (3, 0)\nk = 2\nchart = PieChart({1, k, 3})";
        let c = crate::script::load(script).unwrap();
        let cell = |input: &str| format!("chart = $cell(\"={input}\")");
        let line = |rhs: &str| format!("chart = {rhs}");
        for (old, new, same) in [
            ("PieChart({1, k})", "PieChart[{1,k}]", true),
            ("PieChart({1, k})", "PieChart({1, (k)})", true),
            ("PieChart({1, k})", "PieChart({k, 1})", false),
            ("PieChart({1, k})", "PieChart({1, k, 2})", false),
            ("PieChart({1, k})", "Mean({1, k})", false),
            ("PieChart({1, 2 k})", "PieChart({1, 2 * k})", false),
            ("PieChart({1, 2 (k + 1)})", "PieChart({1, 2 k + 1})", false),
            ("PieChart({1, -f(k)})", "PieChart({1, - f(k)})", true),
            ("PieChart({1, 2 * -k})", "PieChart({1, 2 - k})", false),
            ("PieChart({1, 0.5})", "PieChart({1, 1 / 2})", false),
            ("PieChart({1, 2.0})", "PieChart({1, 2})", false),
            ("PieChart({1, k}, (1, 2))", "PieChart({1, k}, (1, 2))", true),
            (
                "PieChart({1, k}, (1, 2))",
                "PieChart({1, k}, (1, 1 + 1))",
                false,
            ),
            ("PieChart({1, k}, (1, 2))", "PieChart({1, k}, 1, 2)", false),
            (
                "PieChart($arg({1, Tool(A, B)}), $arg(Midpoint(A, B)))",
                "PieChart({1, Tool(A, B)}, Midpoint(A, B))",
                true,
            ),
            (
                "PieChart({1, Tool($arg(Midpoint(A, B)), 2 k)})",
                "PieChart({1, Tool(Midpoint(A, B), 2k)})",
                true,
            ),
            (
                "PieChart({1, Tool(A, B)})",
                "PieChart({1, Tool(B, A)})",
                false,
            ),
            (
                "PieChart({Length(\"1 2\")})",
                "PieChart({Length(\"12\")})",
                false,
            ),
        ] {
            let found = writes_again(&c, &line(old), &line(new));
            assert_eq!(found, same, "{old} -> {new}");
            let quoted = old.contains('"');
            let found = quoted || writes_again(&c, &cell(old), &cell(new));
            assert_eq!(found, same || quoted, "{old} -> {new} in a cell");
        }
    }
}
