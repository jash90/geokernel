// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java (getEquationTypeForLabeling)
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Equation.java (equationOrAssignment)
//   source/shared/common/src/main/javacc/org/geogebra/common/kernel/parser/Parser.jj (command)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Lines with an `=` that name no object: `y = x^2` and `x^2 + y^2 = 9` are
//! equations, `y <= x^2` and `x == 5` comparisons.

use super::{find_top_level, is_command_call, is_command_name, is_variable};
use super::{split_arguments, split_comment, unquoted};
use crate::expr::equation::{beside_coordinate, lone_coordinate, Beside};
use crate::kernel::Construction;

/// The sequence an equation without a label takes its name from
/// (`GeoElement.getDefaultLabel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquationNames {
    /// `y = <rhs>` with no `y` on the right: the letters of functions.
    Functions,
    /// Any other equation: `eq1`, `eq2`, ....
    Numbered,
}

/// What a line with an `=` and without a name defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlabelled<'a> {
    /// The equation the line writes.
    Equation(EquationNames),
    /// The value beside a lone coordinate that is no number: `x = (1, 2)` is
    /// the vector `(1, 2)`, `y = {1, 2}` the list. `processEquationOrAssignment`
    /// labels it `x`, which is no free label, so it takes a default one.
    Value(&'a str),
}

/// The byte position of the first `=` outside strings and brackets that
/// separates two sides: not a part of `==`, `!=`, `<=`, `>=` or `:=`.
pub fn find_equals(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut before = None;
    let mut chars = unquoted(text).peekable();
    while let Some((at, ch)) = chars.next() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            '=' if depth == 0
                && !matches!(before, Some('=' | '!' | '<' | '>' | ':'))
                && chars.peek().is_none_or(|&(_, next)| next != '=') =>
            {
                return Some(at)
            }
            _ => {}
        }
        before = Some(ch);
    }
    None
}

/// Whether the only `=` of `line` belong to comparisons (`y <= x^2`,
/// `x == 5`), so that it is a definition without a name.
pub fn is_unlabelled_comparison(line: &str) -> bool {
    find_top_level(line, '=').is_some()
        && find_top_level(line, ':').is_none()
        && find_equals(line).is_none()
}

/// What `line` defines when its left side is no name. `None` for a definition
/// (`a = 2`, `f(x) = x^2`) and for any line that is no equation.
pub fn unlabelled_equation<'a>(c: &Construction, line: &'a str) -> Option<Unlabelled<'a>> {
    let line = split_comment(line).0;
    let at = find_equals(line)?;
    let (left, right) = (line[..at].trim(), line[at + 1..].trim());
    if left.is_empty()
        || right.is_empty()
        || find_top_level(left, ':').is_some()
        // the lines of the journal and the output slots of a command
        || left.contains(['$', '"', '\0'])
        || left.starts_with('{')
        || c.resolve_label(left).is_some()
        || names_an_object(left)
    {
        return None;
    }
    let Some(coordinate) = lone_coordinate(left) else {
        return Some(Unlabelled::Equation(EquationNames::Numbered));
    };
    Some(match beside_coordinate(c, right) {
        Some(Beside::Value) => Unlabelled::Value(right),
        // `Equation.isExplicitIn("y")`
        Some(Beside::Side(false)) if coordinate == "y" => {
            Unlabelled::Equation(EquationNames::Functions)
        }
        // a command that makes no number: `y = Derivative(x^3)`
        None if is_command_call(right) => Unlabelled::Value(right),
        // A side that cannot be read fails when the equation is defined.
        Some(Beside::Side(_)) | None => Unlabelled::Equation(EquationNames::Numbered),
    })
}

/// Whether the parser reads the left side of an `=` as the name of the
/// object: a label, or a function with its variables (`f(x)`). The
/// coordinates and the constants are no labels, and `sin(x)` or `x(A)` calls
/// a built-in function. `z` stays a name: its equations are planes.
fn names_an_object(left: &str) -> bool {
    let call = left
        .strip_suffix(')')
        .and_then(|left| left.split_once('('))
        .map(|(name, variables)| (name.trim_end(), variables));
    let label = match call {
        Some((name, variables)) => {
            let variables = split_arguments(variables).unwrap_or_default();
            if variables.is_empty()
                || !variables.iter().all(|name| is_variable(name.trim()))
                || crate::expr::is_function_name(name) && !is_command_name(name)
            {
                return false;
            }
            name
        }
        None => left,
    };
    // `x²` is a power, though `is_alphanumeric` takes the exponent
    !label.contains(['\u{b2}', '\u{b3}', '\u{b9}'])
        && !label.contains(|ch| ('\u{2070}'..='\u{2079}').contains(&ch))
        && !matches!(label, "x" | "y")
        && (is_variable(label)
            || matches!(label, "deg" | "\u{212f}")
            || label.strip_prefix('_').is_some_and(is_variable))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::load;

    #[test]
    fn the_separator_of_two_sides_is_no_part_of_a_comparison() {
        assert_eq!(find_equals("y=x^2"), Some(1));
        assert_eq!(find_equals("x² = 4"), Some(4));
        assert_eq!(find_equals("If(a == 1, x, 2) = y"), Some(17));
        for text in ["y <= x", "x >= 2", "a == 2", "a != 2", "a := 2"] {
            assert_eq!(find_equals(text), None, "{text}");
        }
        for text in ["\"x = y\"", "Intersect(x = 1, y = 2)", "{x = 1}", "x^2"] {
            assert_eq!(find_equals(text), None, "{text}");
        }
    }

    #[test]
    fn a_name_on_the_left_makes_a_definition_and_anything_else_an_equation() {
        let c = load("a = 2\nA = (1, 3)\nh(x) = x^2").unwrap();
        for line in [
            "a = 3",
            "b = x",
            "xy = 1",
            "f(x) = x^2",
            "g(s, t) = s t",
            "h'(x) = 2",
            "t_{1} = 4",
            "A1 = 5",
            "$A$1 = 5",
            "g: x = 5",
            "{p, q} = Tangent(A, c)",
            "\"x = 5\"",
            "y <= x^2",
            "z = 3",
            "= x",
            "y =",
        ] {
            assert_eq!(unlabelled_equation(&c, line), None, "{line}");
        }
        for line in ["y = x^2", "y=a x + 1", "y = h(x) # note", "y = x(A)"] {
            let names = unlabelled_equation(&c, line);
            assert_eq!(
                names,
                Some(Unlabelled::Equation(EquationNames::Functions)),
                "{line}"
            );
        }
        for line in [
            "x = 5",
            "y = y^2",
            "x² = 4",
            "x^2 + y^2 = 9",
            "a + 1 = x",
            "h(2) = x",
            "sin(x) = y",
            "x(A) = x",
            "pi = 3",
            "3 = x",
        ] {
            let names = unlabelled_equation(&c, line);
            assert_eq!(
                names,
                Some(Unlabelled::Equation(EquationNames::Numbered)),
                "{line}"
            );
        }
    }

    #[test]
    fn a_coordinate_beside_no_number_leaves_the_value() {
        let c = load("A = (1, 3)\nv = (2, 1)\nB = (3, 5)").unwrap();
        for value in [
            "(1, 2)",
            "{1, 2}",
            "1..3",
            "A",
            "2v",
            "\"x = 5\"",
            "Midpoint(A, B)",
        ] {
            for coordinate in ["x", "y", "(y)"] {
                let line = format!("{coordinate} = {value}");
                let made = unlabelled_equation(&c, &line);
                assert_eq!(made, Some(Unlabelled::Value(value)), "{line}");
            }
        }
        // a truth value is a side
        let made = unlabelled_equation(&c, "y = true");
        assert_eq!(made, Some(Unlabelled::Equation(EquationNames::Functions)));
    }

    #[test]
    fn only_a_line_of_comparisons_lacks_a_name() {
        for line in ["y <= x^2", "x == 5", "1 <= x <= 3"] {
            assert!(is_unlabelled_comparison(line), "{line}");
        }
        for line in ["d: x <= 3", "k = x <= 3", "x < 3", "y = x", "a := 5"] {
            assert!(!is_unlabelled_comparison(line), "{line}");
        }
    }
}
