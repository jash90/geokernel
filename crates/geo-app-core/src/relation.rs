//! The rows of the Relation tool's dialog (`Relation.getRows` and
//! `getExpandedRow`): each numerical finding is "checked numerically", and
//! a true finding with a symbolic check offers "More…", which proves it.

use crate::app::App;
use crate::text::relation_message;
use crate::workbench::RelationProof;
use geo_kernel::algo::prover::Outcome;

/// The menu text of `key` in the desktop locale, with `args`.
fn plain(key: &str, args: &[&str]) -> String {
    geo_kernel::language::plain(geo_kernel::language::Language::Polish, key, args)
}

/// `CheckedNumerically` in the desktop locale.
pub fn checked_numerically() -> String {
    plain("CheckedNumerically", &[])
}

/// The caption of the button (`More` and an ellipsis, `RelationPaneD`).
pub fn more() -> String {
    plain("More", &[]) + "…"
}

impl App {
    /// Whether row `row` of the report offers "More…": the finding is true
    /// and names a symbolic check, and the row was not expanded yet.
    pub fn relation_row_expandable(&self, row: usize) -> bool {
        let Some(report) = self.relation_report.as_ref().and_then(|r| r.get(row)) else {
            return false;
        };
        report.outcome == Some(true)
            && report.check.is_some()
            && !self.relation_labels.is_empty()
            && self.relation_details.get(row).is_some_and(Option::is_none)
    }

    /// Proves row `row` and keeps the text of its expanded row.
    pub fn expand_relation_row(&mut self, row: usize) {
        if !self.relation_row_expandable(row) {
            return;
        }
        let Some(report) = self.relation_report.as_ref().and_then(|r| r.get(row)) else {
            return;
        };
        let (check, message) = (report.check.unwrap_or_default(), report.message);
        let labels = self.relation_labels.clone();
        let proof = self.wb.relation_proof(check, &labels);
        if let Some(slot) = self.relation_details.get_mut(row) {
            *slot = Some(expanded_row(relation_message(message), proof));
        }
    }
}

/// The text of an expanded row: the finding and the symbolic answer.
pub fn expanded_row(info: &str, proof: Option<RelationProof>) -> String {
    let generally = |conditions: &str| plain("GenerallyTrueAcondB", &[info, conditions]);
    let checked = || format!("{info}\n{}", checked_numerically());
    let Some(proof) = proof.filter(|p| p.defined) else {
        return checked();
    };
    // `TrueOnPartsFalseOnParts` has no Polish text: the English one
    match proof.outcome {
        Outcome::Unknown | Outcome::Undecided => checked(),
        Outcome::False => format!("{info}\n{}", plain("FalseInGeneral", &[])),
        Outcome::TrueOnComponents => format!("{info}\n{}", plain("TrueOnPartsFalseOnParts", &[])),
        Outcome::TrueUnreadable => generally(&plain("ConstructionNotDegenerate", &[])),
        Outcome::True(texts) | Outcome::TrueFormula { texts, .. } => {
            if texts.is_empty() {
                format!("{info}\n{}", plain("AlwaysTrue", &[]))
            } else if texts.len() == 1 && texts[0] == "\u{2026}" {
                generally(&plain("ConstructionNotDegenerate", &[]))
            } else {
                // `formatConditions`: each condition but the last is
                // followed by the lowercase `Symbol.And`
                let and = format!(" {}\n", plain("Symbol.And", &[]).to_lowercase());
                let mut conditions: Vec<String> = texts.iter().map(|t| condition(t)).collect();
                conditions.sort_by_cached_key(|text| text.to_lowercase());
                generally(&conditions.join(&and))
            }
        }
    }
}

/// A condition as `AlgoProveDetails` words it for the relation tool
/// (`AandBareNotEqual`, `TriangleABCnonDegenerate` and the other kinds of
/// `RelationNumerical`); a condition of quantities keeps its text.
fn condition(text: &str) -> String {
    let Some((name, rest)) = text.split_once('[') else {
        return text.to_owned();
    };
    let labels: Vec<&str> = rest.trim_end_matches(']').split(',').collect();
    match (name, labels.as_slice()) {
        ("AreEqual", [a, b]) => plain("AandBareNotEqual", &[a, b]),
        ("AreCollinear", [a, b, c]) => plain("TriangleABCnonDegenerate", &[&format!("{a}{b}{c}")]),
        ("AreParallel", [a, b]) => plain("AIntersectsWithB", &[a, b]),
        ("ArePerpendicular", [a, b]) => plain("AandBareNotPerpendicular", &[a, b]),
        ("AreCongruent", [a, b]) => plain("AdoesNothaveTheSameLengthAsB", &[a, b]),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::Tool;

    fn app(script: &str) -> App {
        let mut app = App::new(crate::workbench::Workbench::default(), None);
        for line in script.lines() {
            app.wb.run_line(line).unwrap();
        }
        app.select_tool(Tool::Relation);
        app
    }

    fn report(app: &mut App, labels: &[&str]) {
        app.apply_outcome(crate::tools::Outcome::Relation(
            labels.iter().map(|l| (*l).to_owned()).collect(),
        ));
    }

    fn row(app: &App, message: &str) -> usize {
        app.relation_report
            .as_ref()
            .unwrap()
            .iter()
            .position(|r| relation_message(r.message) == message || r.message == message)
            .unwrap_or_else(|| panic!("{message}: {:?}", app.relation_report))
    }

    #[test]
    fn more_proves_parallel_lines_and_leaves_no_trace() {
        let mut app = app("A = (0, 0)\nB = (2, 1)\nC = (0, 3)\na = Line(A, B)\nb = Line(C, a)");
        let before = app.wb.construction().len();
        let depth = app.wb.undo_depth();
        let snapshot = app.wb.snapshot_text();
        report(&mut app, &["a", "b"]);
        let index = row(&app, "The lines are parallel.");
        assert!(app.relation_row_expandable(index));
        app.expand_relation_row(index);
        let text = app.relation_details[index].clone().unwrap();
        assert_eq!(
            text,
            "Jest prawdą, że ogólnie: Proste są równoległe. pod warunkiem: A i B nie są równe"
        );
        assert!(!app.relation_row_expandable(index));
        assert_eq!(app.wb.construction().len(), before);
        assert_eq!(app.wb.undo_depth(), depth);
        assert_eq!(app.wb.snapshot_text(), snapshot);
        // the labels the proof used are free again
        assert!(app.wb.construction().id("relationProof").is_none());
    }

    #[test]
    fn a_relation_true_by_chance_is_false_in_general() {
        let mut app =
            app("A = (0, 0)\nB = (2, 0)\nC = (0, 1)\nD = (2, 1)\na = Line(A, B)\nb = Line(C, D)");
        report(&mut app, &["a", "b"]);
        let index = row(&app, "The lines are parallel.");
        app.expand_relation_row(index);
        let text = app.relation_details[index].clone().unwrap();
        assert!(text.ends_with("(ogólnie fałsz)"), "{text}");
    }

    /// Expands the first row whose symbolic check is `check`.
    fn expand(app: &mut App, check: &str) -> String {
        let index = app
            .relation_report
            .as_ref()
            .unwrap()
            .iter()
            .position(|r| r.check == Some(check) && r.outcome == Some(true))
            .unwrap_or_else(|| panic!("{check}: {:?}", app.relation_report));
        app.expand_relation_row(index);
        app.relation_details[index].clone().unwrap()
    }

    #[test]
    fn other_checks_prove_and_restore_the_construction() {
        let mut app = app(
            "A = (0, 0)\nB = (3, 0)\nC = (0, 3)\nc = Circle(A, B)\nP = Point(c)\n\
             t = Tangent(B, c)\ns = Segment(A, B)\nu = Segment(A, C)",
        );
        let snapshot = app.wb.snapshot_text();
        for (labels, check) in [
            (["P", "c"], "IsOnPath"),
            (["c", "P"], "IsOnPath"),
            (["t", "c"], "IsTangent"),
            (["c", "t"], "IsTangent"),
            (["s", "u"], "AreCongruent"),
        ] {
            report(&mut app, &labels);
            let text = expand(&mut app, check);
            assert!(
                !text.ends_with(&checked_numerically()),
                "{labels:?} {check}: {text}"
            );
            if check == "AreCongruent" {
                assert!(text.ends_with("(ogólnie fałsz)"), "{text}");
            }
            assert_eq!(app.wb.snapshot_text(), snapshot, "{check} {labels:?}");
        }
        // a later proof of the same statement gives the same answer
        report(&mut app, &["t", "c"]);
        let first = expand(&mut app, "IsTangent");
        report(&mut app, &["t", "c"]);
        assert_eq!(expand(&mut app, "IsTangent"), first);
    }

    #[test]
    fn conic_path_points_and_an_exterior_tangent_have_symbolic_answers() {
        let mut app = app(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 4)\nD = (-2, -2)\nE = (2, -2)\n\
             H = (5, 0)\ng = Line(D, E)\nc = Circle(A, B)\nt = Tangent(H, c)\n\
             p = Parabola(A, g)\nP = Point(p, 1)\n\
             e = Ellipse(A, B, C)\nQ = Point(e)",
        );
        let snapshot = app.wb.snapshot_text();
        for (labels, check) in [
            (["P", "p"], "IsOnPath"),
            (["Q", "e"], "IsOnPath"),
            (["t_{1}", "c"], "IsTangent"),
            (["t_{2}", "c"], "IsTangent"),
        ] {
            report(&mut app, &labels);
            let text = expand(&mut app, check);
            assert!(
                !text.ends_with(&checked_numerically()),
                "{labels:?} {check}: {text}"
            );
            if check == "IsTangent" {
                assert!(text.contains("A i B nie są równe i\n"), "{text}");
                assert!(text.contains("f nie ma tej samej długości co h"), "{text}");
            }
            assert_eq!(app.wb.snapshot_text(), snapshot, "{labels:?}");
        }
    }

    #[test]
    fn expanded_rows_follow_the_reference_wording() {
        let proof = |outcome| {
            Some(RelationProof {
                outcome,
                defined: true,
            })
        };
        assert_eq!(expanded_row("x", None), "x\nzbadane ilościowo");
        assert_eq!(
            expanded_row("x", proof(Outcome::TrueUnreadable)),
            "Jest prawdą, że ogólnie: x pod warunkiem: konstrukcja nie jest zdegenerowana"
        );
        assert_eq!(
            expanded_row(
                "x",
                proof(Outcome::True(vec!["AreEqual[A,B]".into(), "AreCollinear[A,B,C]".into()]))
            ),
            "Jest prawdą, że ogólnie: x pod warunkiem: A i B nie są równe i\nTrójkąt ABC jest niezdegenerowany"
        );
        assert_eq!(
            expanded_row(
                "x",
                Some(RelationProof {
                    outcome: Outcome::True(vec![]),
                    defined: false
                })
            ),
            "x\nzbadane ilościowo"
        );
    }
}
